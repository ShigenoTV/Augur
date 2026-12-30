import { t } from "@augur/ui";
import { useEffect, useRef, useState } from "react";
import {
  commands,
  isAppError,
  isTauri,
  type BuildCraftPiece,
  type BuildCraftPiecePoe1,
  type BuildCraftProgress,
  type ForgePlanRequest,
  type ForgePoe1Request,
} from "../bridge";
import { ConversionBudget, DeviseBudgetSelect } from "./DeviseBudgetSelect";
import { useOutilsCraft, type JeuCraft, type OutilsCraft, type PlanBuild as Plan } from "./craftJeu";
import { formatGain, pobSlotLabel, readBudget } from "./gap";
import { InfoAction } from "./retours";

const btn = "rounded-chip px-3 py-1.5 text-sm font-semibold disabled:opacity-50";
const btnPrimary = `${btn} bg-accent text-accent-ink hover:bg-accent-strong`;
const btnSecondary = `${btn} border border-ink-600 text-text-primary hover:bg-ink-800`;
const champ =
  "min-w-0 rounded-chip border border-ink-700 bg-ink-950 px-2 py-1.5 text-sm text-text-primary placeholder:text-text-subtle";
const message = (err: unknown) => (isAppError(err) ? err.message : String(err));

/** Demande Forge d'une pièce à crafter (null : rien à suivre dans la Forge). */
type Piece = BuildCraftPiece | BuildCraftPiecePoe1;

export function demandePiece(p: Piece): ForgePlanRequest | ForgePoe1Request | null {
  if (p.action.type === "ameliorer") return p.action.craft.demande;
  if (p.action.type === "crafterNeuf") return p.action.variante.demande;
  return null;
}

/**
 * Plan de craft du build entier (PoE 2) : pour chaque emplacement de la cible,
 * améliorer l'objet porté, crafter l'objet de la cible depuis une base neuve ou
 * acheter l'unique ; liste de courses dans un budget global.
 */
export function BuildCraftPlan({ game = "poe2" }: { game?: JeuCraft }) {
  const outils = useOutilsCraft(game);
  const [saisie, setSaisie] = useState(game === "poe1" ? "1000" : "500");
  const [busy, setBusy] = useState(false);
  const [progres, setProgres] = useState<BuildCraftProgress | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [info, setInfo] = useState<string | null>(null);
  const [plan, setPlan] = useState<Plan | null>(null);
  const minuteur = useRef<ReturnType<typeof setInterval> | null>(null);

  useEffect(() => () => {
    if (minuteur.current) clearInterval(minuteur.current);
  }, []);

  const budget = outils.monnaie.versCalcul(readBudget(saisie));

  async function calculer() {
    if (budget === null) return;
    setBusy(true);
    setError(null);
    setInfo(null);
    setPlan(null);
    setProgres(null);
    if (isTauri()) {
      minuteur.current = setInterval(() => {
        void commands
          .getBuildCraftProgress()
          .then(setProgres)
          .catch(() => undefined);
      }, 1000);
    }
    try {
      setPlan(await outils.planifier(budget));
    } catch (err) {
      setError(message(err));
    } finally {
      if (minuteur.current) clearInterval(minuteur.current);
      minuteur.current = null;
      setBusy(false);
    }
  }

  async function suivre(p: Piece) {
    const d = demandePiece(p);
    if (!d) return;
    setError(null);
    setInfo(null);
    try {
      await outils.suivre(d);
      setInfo(t("Plan suivi dans la Forge : copie l'objet en jeu (Ctrl+Alt+C) et l'overlay donne l'étape suivante."));
    } catch (err) {
      setError(message(err));
    }
  }

  async function acheter(p: Piece) {
    setError(null);
    try {
      if (p.action.type === "crafterNeuf") await outils.acheterBase(p.action.baseId, p.action.ilvl);
      else await commands.openTargetSearch(p.emplacement);
    } catch (err) {
      setError(message(err));
    }
  }

  return (
    <div className="space-y-3 border-t border-ink-800 pt-3">
      <h3 className="font-semibold text-text-primary">{t("Plan de craft du build")}</h3>
      <p className="text-xs text-text-subtle">
        {t("Pour chaque pièce de la cible, Augur calcule les crafts qui améliorent l'objet porté et l'objet entier à crafter, puis choisit la meilleure combinaison dans ton budget total : une pièce peut prendre un craft moins cher pour en financer un autre. Les emplacements vides passent d'abord, les uniques s'achètent.")}
      </p>
      <div className="flex flex-wrap items-center gap-2">
        <input
          inputMode="decimal"
          value={saisie}
          onChange={(e) => setSaisie(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && !busy && void calculer()}
          aria-label={t("Budget total")}
          className={`${champ} w-28`}
        />
        <DeviseBudgetSelect b={outils.monnaie} className={champ} />
        <span className="text-text-muted">{t("au total")}</span>
        <button type="button" onClick={() => void calculer()} disabled={busy || budget === null} className={btnPrimary}>
          {busy ? t("Calcul…") : t("Planifier le build")}
        </button>
        {busy && (
          <button type="button" onClick={() => void commands.cancelBuildCraft()} className={btnSecondary}>
            {t("Arrêter")}
          </button>
        )}
      </div>
      <ConversionBudget b={outils.monnaie} montant={budget} format={outils.formatBase} />
      {busy && (
        <p className="text-xs text-text-subtle">
          {progres && progres.total > 0 && progres.done < progres.total
            ? t("Emplacement {n} sur {total} : {slot}", { n: progres.done + 1, total: progres.total, slot: pobSlotLabel(progres.slot) })
            : t("Deux voies par pièce, plusieurs plans de Forge chacune : une à quelques minutes.")}
        </p>
      )}
      {error && <p className="text-xs text-signal-loss">{error}</p>}
      {info && <InfoAction texte={info} />}
      {plan && <Resultat plan={plan} outils={outils} onSuivre={(p) => void suivre(p)} onAcheter={(p) => void acheter(p)} />}
    </div>
  );
}

function libelleAction(p: Piece): string {
  switch (p.action.type) {
    case "atteint":
      return t("Déjà atteint");
    case "acheterUnique":
      return t("Acheter l'unique {nom}", { nom: p.action.nom });
    case "ameliorer":
      return t("Améliorer l'objet porté : {mods}", { mods: p.action.craft.mods.map((m) => m.minimum).join(", ") });
    case "crafterNeuf":
      return p.action.realiste
        ? t("Crafter l'objet entier sur une base {base} neuve", { base: p.action.base })
        : t("Crafter la version faisable sur une base {base} neuve", { base: p.action.base });
    case "impossible":
      return t("Pas de craft calculable : {raison}", { raison: p.action.raison });
  }
}

function Resultat({
  plan,
  outils,
  onSuivre,
  onAcheter,
}: {
  plan: Plan;
  outils: OutilsCraft;
  onSuivre: (p: Piece) => void;
  onAcheter: (p: Piece) => void;
}) {
  const formatEx = outils.format;
  return (
    <div className="space-y-2">
      <p className="text-sm text-text-primary">
        {t("Dans le budget : {cout} sur {budget}, gain cumulé {gain}.", {
          cout: formatEx(plan.coutDansBudget),
          budget: formatEx(plan.budget),
          gain: formatGain(plan.gainDansBudget),
        })}{" "}
        {plan.coutTotal > plan.coutDansBudget + 1e-6 && (
          <span className="text-text-muted">{t("Tout crafter : environ {cout}.", { cout: formatEx(plan.coutTotal) })}</span>
        )}
      </p>
      <ol className="space-y-1.5">
        {(plan.pieces as Piece[]).map((p) => (
          <li
            key={p.emplacement}
            className={`space-y-0.5 rounded-panel border px-3 py-2 ${p.dansBudget ? "border-accent/40 bg-ink-950" : "border-ink-800 bg-ink-950"}`}
          >
            <p className="text-sm">
              {p.rang !== null && <span className="mr-1 font-semibold text-accent">{p.rang}.</span>}
              <span className="font-semibold text-text-primary">{pobSlotLabel(p.emplacement)}</span>
              {p.cible && <span className="text-text-subtle"> · {p.cible}</span>}
            </p>
            <p className={p.action.type === "impossible" ? "text-xs text-signal-warn" : "text-xs text-text-muted"}>{libelleAction(p)}</p>
            {p.cout !== null && (
              <p className="text-xs">
                <span className="text-text-muted">{t("Coût moyen {cout}", { cout: formatEx(p.cout) })}</span>
                {p.gain !== null && <span className="font-semibold text-signal-gain"> · {t("Gain {gain}", { gain: formatGain(p.gain) })}</span>}
                {p.porte === null && <span className="text-text-subtle"> · {t("emplacement vide, à combler en premier")}</span>}
                {!p.dansBudget && <span className="text-signal-warn"> · {t("hors budget")}</span>}
              </p>
            )}
            {p.autreCout !== null && (
              <p className="text-xs text-text-subtle">
                {p.action.type === "ameliorer"
                  ? t("Crafter l'objet entier : {cout}, gain {gain}", { cout: formatEx(p.autreCout), gain: formatGain(p.autreGain) })
                  : t("Améliorer l'objet porté : {cout}, gain {gain}", { cout: formatEx(p.autreCout), gain: formatGain(p.autreGain) })}
              </p>
            )}
            {(demandePiece(p) || p.action.type === "acheterUnique" || p.action.type === "crafterNeuf") && (
              <div className="flex flex-wrap gap-2 pt-1">
                {demandePiece(p) && (
                  <button type="button" onClick={() => onSuivre(p)} className={btnSecondary}>
                    {t("Suivre dans la Forge")}
                  </button>
                )}
                {p.action.type === "crafterNeuf" && (
                  <button type="button" onClick={() => onAcheter(p)} className={btnSecondary}>
                    {t("Acheter la base")}
                  </button>
                )}
                {p.action.type === "acheterUnique" && (
                  <button type="button" onClick={() => onAcheter(p)} className={btnSecondary}>
                    {t("Chercher sur le trade")}
                  </button>
                )}
              </div>
            )}
          </li>
        ))}
      </ol>
      <p className="text-xs text-text-subtle">
        {t("Gain cumulé approximatif : les gains de chaque pièce ne s'additionnent pas exactement.")}
      </p>
    </div>
  );
}
