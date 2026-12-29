import { t } from "@augur/ui";
import { useContext, useEffect, useRef, useState } from "react";
import { commands, isAppError, isTauri, type BuildCraftProgress, type CraftProposed, type GearBudgetPart, type GearBudgetSplit } from "../bridge";
import { AffichageContext, useCout } from "./devise";
import { formatGain, pobSlotLabel, readBudget } from "./gap";

const btn = "rounded-chip px-3 py-1.5 text-sm font-semibold disabled:opacity-50";
const btnPrimary = `${btn} bg-accent text-accent-ink hover:bg-accent-strong`;
const btnSecondary = `${btn} border border-ink-600 text-text-primary hover:bg-ink-800`;
const champ =
  "min-w-0 rounded-chip border border-ink-700 bg-ink-950 px-2 py-1.5 text-sm text-text-primary placeholder:text-text-subtle";
const message = (err: unknown) => (isAppError(err) ? err.message : String(err));

type Unite = "exalt" | "divine";

/** Budget saisi → Exalted (null : saisie invalide ou taux de la Divine inconnu). */
export function budgetEnExalted(saisi: number | null, unite: Unite, tauxDivine: number): number | null {
  if (saisi === null) return null;
  if (unite === "exalt") return saisi;
  return tauxDivine > 0 ? saisi * tauxDivine : null;
}

/** Texte d'un craft : mods ajoutés ou remplacés. */
export function texteCraft(c: CraftProposed): string {
  return c.mods
    .map((m) =>
      m.remplace
        ? t("{actuel} → {minimum} ou mieux", { actuel: m.remplace, minimum: m.minimum })
        : t("Ajouter {minimum} ou mieux", { minimum: m.minimum }),
    )
    .join(" ; ");
}

/**
 * Répartir un budget sur l'équipement (PoE 2, sans cible) : un budget global,
 * et Augur choisit au plus un craft par objet porté pour le meilleur gain total.
 */
export function GearBudget() {
  const { affichage } = useContext(AffichageContext);
  const tauxDivine = affichage.taux.divine;
  const [saisie, setSaisie] = useState("50");
  const [unite, setUnite] = useState<Unite>("exalt");
  const [busy, setBusy] = useState(false);
  const [progres, setProgres] = useState<BuildCraftProgress | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [info, setInfo] = useState<string | null>(null);
  const [res, setRes] = useState<GearBudgetSplit | null>(null);
  const minuteur = useRef<ReturnType<typeof setInterval> | null>(null);

  useEffect(() => () => {
    if (minuteur.current) clearInterval(minuteur.current);
  }, []);

  const budget = budgetEnExalted(readBudget(saisie), unite, tauxDivine);

  async function calculer() {
    if (budget === null) return;
    setBusy(true);
    setError(null);
    setInfo(null);
    setRes(null);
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
      setRes(await commands.splitGearBudget(budget));
    } catch (err) {
      setError(message(err));
    } finally {
      if (minuteur.current) clearInterval(minuteur.current);
      minuteur.current = null;
      setBusy(false);
    }
  }

  async function suivre(c: CraftProposed) {
    setError(null);
    setInfo(null);
    try {
      await commands.planForgeCraft(c.demande);
      setInfo(t("Plan suivi dans la Forge : copie l'objet en jeu (Ctrl+Alt+C) et l'overlay donne l'étape suivante."));
    } catch (err) {
      setError(message(err));
    }
  }

  async function acheter(p: GearBudgetPart) {
    setError(null);
    try {
      // Prix maximal : la part du budget de cette pièce, sinon ce qui reste du budget.
      const plafond = p.craft ? p.craft.coutMoyen : res ? Math.max(res.budget - res.cout, 0) : null;
      await commands.openSlotUpgradeSearch(p.emplacement, plafond && plafond > 0 ? plafond : null);
    } catch (err) {
      setError(message(err));
    }
  }

  return (
    <div className="space-y-3">
      <p className="text-xs text-text-subtle">
        {t("Un budget pour tout l'équipement : Augur calcule les crafts de chaque objet porté, puis choisit au plus un craft par objet pour que le gain total de DPS et d'EHP soit le plus haut possible sans dépasser le budget. Un craft moins cher sur une pièce peut en financer un autre ailleurs.")}
      </p>
      <div className="flex flex-wrap items-center gap-2">
        <input
          inputMode="decimal"
          value={saisie}
          onChange={(e) => setSaisie(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && !busy && void calculer()}
          aria-label={t("Budget total")}
          className={`${champ} w-24`}
        />
        <select value={unite} onChange={(e) => setUnite(e.target.value as Unite)} aria-label={t("Monnaie du budget")} className={champ}>
          <option value="exalt">exalts</option>
          <option value="divine" disabled={!(tauxDivine > 0)}>
            divines
          </option>
        </select>
        <button type="button" onClick={() => void calculer()} disabled={busy || budget === null} className={btnPrimary}>
          {busy ? t("Calcul…") : t("Répartir le budget")}
        </button>
        {busy && (
          <button type="button" onClick={() => void commands.cancelBuildCraft()} className={btnSecondary}>
            {t("Arrêter")}
          </button>
        )}
      </div>
      {unite === "divine" && budget !== null && (
        <p className="text-xs text-text-subtle">{t("Soit {n} exalts au cours du marché.", { n: Math.round(budget) })}</p>
      )}
      {busy && (
        <p className="text-xs text-text-subtle">
          {progres && progres.total > 0 && progres.done < progres.total
            ? t("Objet {n} sur {total} : {slot}", { n: progres.done + 1, total: progres.total, slot: pobSlotLabel(progres.slot) })
            : t("Plusieurs plans de Forge par objet porté : une à quelques minutes.")}
        </p>
      )}
      {error && <p className="text-xs text-signal-loss">{error}</p>}
      {info && <p className="text-xs text-signal-gain">{info}</p>}
      {res && <Resultat r={res} onSuivre={(c) => void suivre(c)} onAcheter={(p) => void acheter(p)} />}
    </div>
  );
}

function Resultat({
  r,
  onSuivre,
  onAcheter,
}: {
  r: GearBudgetSplit;
  onSuivre: (c: CraftProposed) => void;
  onAcheter: (p: GearBudgetPart) => void;
}) {
  const formatEx = useCout();
  const retenues = r.parts.filter((p) => p.craft);
  return (
    <div className="space-y-2">
      {retenues.length === 0 ? (
        <p className="text-signal-warn">{t("Aucun craft rentable ne tient dans ce budget.")}</p>
      ) : (
        <p className="text-sm text-text-primary">
          {t("Répartition : {cout} sur {budget}, gain total {gain}.", {
            cout: formatEx(r.cout),
            budget: formatEx(r.budget),
            gain: formatGain(r.gain),
          })}{" "}
          {r.gainSansLimite > r.gain + 1e-6 && (
            <span className="text-text-muted">
              {t("Le meilleur craft de chaque pièce : environ {cout} pour {gain}.", {
                cout: formatEx(r.coutSansLimite),
                gain: formatGain(r.gainSansLimite),
              })}
            </span>
          )}
        </p>
      )}
      <ol className="space-y-1.5">
        {r.parts.map((p) => (
          <li
            key={p.emplacement}
            className={`space-y-0.5 rounded-panel border px-3 py-2 ${p.craft ? "border-accent/40 bg-ink-950" : "border-ink-800 bg-ink-950"}`}
          >
            <p className="text-sm">
              <span className="font-semibold text-text-primary">{pobSlotLabel(p.emplacement)}</span>
              <span className="text-text-subtle"> · {p.objet}</span>
            </p>
            {p.craft ? (
              <>
                <p className="text-xs text-text-muted">{texteCraft(p.craft)}</p>
                <p className="text-xs">
                  <span className="text-text-muted">{t("Coût moyen {cout}", { cout: formatEx(p.craft.coutMoyen) })}</span>
                  {p.craft.coutP90 !== null && (
                    <span className="text-text-subtle"> · {t("9 fois sur 10 au plus {cout}", { cout: formatEx(p.craft.coutP90) })}</span>
                  )}
                  <span className="font-semibold text-signal-gain"> · {t("Gain {gain}", { gain: formatGain(p.craft.gain) })}</span>
                  <span className="text-text-subtle">
                    {" "}
                    ({p.craft.gainDps !== null && `DPS ${formatGain(p.craft.gainDps)}, `}EHP {formatGain(p.craft.gainEhp)})
                  </span>
                </p>
                {p.craft.peutAbimer && (
                  <p className="text-xs text-signal-warn">{t("Le plan peut retirer des mods de l'objet ou repartir d'une base neuve s'il rate.")}</p>
                )}
              </>
            ) : (
              <p className="text-xs text-text-subtle">
                {p.raison
                  ? t("Rien à crafter : {raison}", { raison: p.raison })
                  : t("Rien sur cette pièce : le budget rapporte plus ailleurs.")}
                {p.raison && p.moinsCher !== null && ` ${t("Le moins cher demande environ {cout}.", { cout: formatEx(p.moinsCher) })}`}
              </p>
            )}
            {p.meilleurSeul && (
              <p className="text-xs text-text-subtle">
                {t("Avec plus de budget : {craft}, {cout}, gain {gain}", {
                  craft: texteCraft(p.meilleurSeul),
                  cout: formatEx(p.meilleurSeul.coutMoyen),
                  gain: formatGain(p.meilleurSeul.gain),
                })}
              </p>
            )}
            <div className="flex flex-wrap gap-2 pt-1">
              {p.craft && (
                <button type="button" onClick={() => onSuivre(p.craft!)} className={btnSecondary}>
                  {t("Suivre dans la Forge")}
                </button>
              )}
              <button type="button" onClick={() => onAcheter(p)} className={btnSecondary}>
                {t("Ou acheter")}
              </button>
            </div>
          </li>
        ))}
      </ol>
      <div className="space-y-0.5 text-xs text-text-subtle">
        <p>{t("Gain total approximatif : les gains de chaque pièce ne s'additionnent pas exactement.")}</p>
        {!r.dpsCalcule && <p>{t("Augur ne calcule pas le DPS de cette compétence : seul l'EHP compte.")}</p>}
        {r.parts.some((p) => p.approximatif) && <p>{t("Gain approximatif : une partie du build n'est pas encore traduite.")}</p>}
      </div>
    </div>
  );
}
