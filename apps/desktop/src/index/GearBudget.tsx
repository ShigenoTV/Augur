import { t } from "@augur/ui";
import { useEffect, useRef, useState } from "react";
import {
  commands,
  isAppError,
  isTauri,
  type BuildCraftProgress,
  type CraftProposed,
  type CraftProposedPoe1,
  type ForgePoe1Request,
  type GearBudgetBuy,
  type GearBudgetPart,
  type GearBudgetSplit,
} from "../bridge";
import { useOutilsCraft, type JeuCraft } from "./craftJeu";
import { ConversionBudget, DeviseBudgetSelect } from "./DeviseBudgetSelect";
import { formatGain, pobSlotLabel, readBudget } from "./gap";
import { InfoAction } from "./retours";

const btn = "rounded-chip px-3 py-1.5 text-sm font-semibold disabled:opacity-50";
const btnPrimary = `${btn} bg-accent text-accent-ink hover:bg-accent-strong`;
const btnSecondary = `${btn} border border-ink-600 text-text-primary hover:bg-ink-800`;
const champ =
  "min-w-0 rounded-chip border border-ink-700 bg-ink-950 px-2 py-1.5 text-sm text-text-primary placeholder:text-text-subtle";
const message = (err: unknown) => (isAppError(err) ? err.message : String(err));

type Craft = CraftProposed | CraftProposedPoe1;
type Split = GearBudgetSplit<Craft>;
type Part = GearBudgetPart<Craft>;

/** Texte d'un craft : mods ajoutés ou remplacés. */
export function texteCraft(c: Craft): string {
  return c.mods
    .map((m) =>
      m.remplace
        ? t("{actuel} → {minimum} ou mieux", { actuel: m.remplace, minimum: m.minimum })
        : t("Ajouter {minimum} ou mieux", { minimum: m.minimum }),
    )
    .join(" ; ");
}

/**
 * Répartir un budget sur l'équipement (sans cible, PoE 2 et PoE 1) : un budget
 * global, et Augur choisit au plus un craft par objet porté pour le meilleur
 * gain total.
 */
export function GearBudget({ game = "poe2" }: { game?: JeuCraft }) {
  const poe1 = game === "poe1";
  const outils = useOutilsCraft(game);
  const monnaie = outils.monnaie;
  const [saisie, setSaisie] = useState(poe1 ? "500" : "50");
  const [busy, setBusy] = useState(false);
  const [progres, setProgres] = useState<BuildCraftProgress | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [info, setInfo] = useState<string | null>(null);
  const [res, setRes] = useState<Split | null>(null);
  const [comparerAchats, setComparerAchats] = useState(true);
  const minuteur = useRef<ReturnType<typeof setInterval> | null>(null);

  useEffect(() => () => {
    if (minuteur.current) clearInterval(minuteur.current);
  }, []);

  const budget = monnaie.versCalcul(readBudget(saisie));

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
      setRes(
        poe1
          ? await commands.splitGearBudgetPoe1(budget, comparerAchats)
          : await commands.splitGearBudget(budget, comparerAchats),
      );
    } catch (err) {
      setError(message(err));
    } finally {
      if (minuteur.current) clearInterval(minuteur.current);
      minuteur.current = null;
      setBusy(false);
    }
  }

  async function suivre(c: Craft) {
    setError(null);
    setInfo(null);
    try {
      if (poe1) await commands.followProposedCraftPoe1(c.demande as ForgePoe1Request);
      else await commands.planForgeCraft((c as CraftProposed).demande);
      setInfo(t("Plan suivi dans la Forge : copie l'objet en jeu (Ctrl+Alt+C) et l'overlay donne l'étape suivante."));
    } catch (err) {
      setError(message(err));
    }
  }

  async function copierMessage(a: GearBudgetBuy) {
    if (!a.whisper) return;
    setError(null);
    try {
      await commands.copyWhisper(a.whisper);
      setInfo(t("Message au vendeur copié : colle-le dans le chat du jeu."));
    } catch (err) {
      setError(message(err));
    }
  }

  async function acheter(p: Part) {
    setError(null);
    try {
      // Prix maximal : la part du budget de cette pièce, sinon ce qui reste du budget.
      const plafond = p.craft
        ? p.craft.coutMoyen
        : p.achat
          ? p.achat.prix
          : res
            ? Math.max(res.budget - res.cout, 0)
            : null;
      const max = plafond && plafond > 0 ? plafond : null;
      if (poe1) await commands.openSlotUpgradeSearchPoe1(p.emplacement, max);
      else await commands.openSlotUpgradeSearch(p.emplacement, max);
    } catch (err) {
      setError(message(err));
    }
  }

  return (
    <div className="space-y-3">
      <p className="text-xs text-text-subtle">
        {t("Un budget pour tout l'équipement : Augur calcule les crafts de chaque objet porté, puis choisit au plus un craft par objet pour que le gain total de DPS et d'EHP soit le plus haut possible sans dépasser le budget. Un craft moins cher sur une pièce peut en financer un autre ailleurs.")}
      </p>
      <label className="flex items-center gap-2 text-xs text-text-muted">
        <input type="checkbox" checked={comparerAchats} onChange={(e) => setComparerAchats(e.target.checked)} disabled={busy} />
        {t("Comparer avec les objets en vente : deux recherches sur le site de trade par objet porté, aux limites de GGG.")}
      </label>
      <div className="flex flex-wrap items-center gap-2">
        <input
          inputMode="decimal"
          value={saisie}
          onChange={(e) => setSaisie(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && !busy && void calculer()}
          aria-label={t("Budget total")}
          className={`${champ} w-24`}
        />
        <DeviseBudgetSelect b={monnaie} className={champ} />
        <button type="button" onClick={() => void calculer()} disabled={busy || budget === null} className={btnPrimary}>
          {busy ? t("Calcul…") : t("Répartir le budget")}
        </button>
        {busy && (
          <button type="button" onClick={() => void commands.cancelBuildCraft()} className={btnSecondary}>
            {t("Arrêter")}
          </button>
        )}
      </div>
      <ConversionBudget b={monnaie} montant={budget} format={outils.formatBase} />
      {busy && (
        <p className="text-xs text-text-subtle">
          {progres && progres.total > 0 && progres.done < progres.total
            ? t("Objet {n} sur {total} : {slot}", { n: progres.done + 1, total: progres.total, slot: pobSlotLabel(progres.slot) })
            : t("Plusieurs plans de Forge par objet porté : une à quelques minutes.")}
        </p>
      )}
      {error && <p className="text-xs text-signal-loss">{error}</p>}
      {info && <InfoAction texte={info} />}
      {res && (
        <Resultat
          r={res}
          format={outils.format}
          onSuivre={(c) => void suivre(c)}
          onAcheter={(p) => void acheter(p)}
          onCopier={(a) => void copierMessage(a)}
        />
      )}
    </div>
  );
}

function Resultat({
  r,
  format: formatEx,
  onSuivre,
  onAcheter,
  onCopier,
}: {
  r: Split;
  format: (v: number | null | undefined) => string;
  onSuivre: (c: Craft) => void;
  onAcheter: (p: Part) => void;
  onCopier: (a: GearBudgetBuy) => void;
}) {
  const retenues = r.parts.filter((p) => p.craft || p.achat);
  return (
    <div className="space-y-2">
      {retenues.length === 0 ? (
        <p className="text-signal-warn">
          {r.avecAchats
            ? t("Aucun craft ni achat rentable ne tient dans ce budget.")
            : t("Aucun craft rentable ne tient dans ce budget.")}
        </p>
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
            className={`space-y-0.5 rounded-panel border px-3 py-2 ${p.craft || p.achat ? "border-accent/40 bg-ink-950" : "border-ink-800 bg-ink-950"}`}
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
            ) : p.achat ? (
              <LigneAchat a={p.achat} format={formatEx} retenu />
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
            {p.meilleurAchat && <LigneAchat a={p.meilleurAchat} format={formatEx} retenu={false} />}
            {r.avecAchats && !p.achat && !p.meilleurAchat && !r.achatsInterrompus && (
              <p className="text-xs text-text-subtle">{t("Aucun objet en vente qui rapporte plus dans ce budget.")}</p>
            )}
            <div className="flex flex-wrap gap-2 pt-1">
              {(p.achat ?? p.meilleurAchat)?.whisper && (
                <button type="button" onClick={() => onCopier((p.achat ?? p.meilleurAchat)!)} className={btnSecondary}>
                  {t("Copier le message au vendeur")}
                </button>
              )}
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
        {r.achatsInterrompus && (
          <p className="text-signal-warn">
            {t("Recherche des objets en vente arrêtée ({raison}) : les pièces suivantes n'ont que des crafts.", {
              raison: r.achatsInterrompus,
            })}
          </p>
        )}
        {r.parts.some((p) => p.approximatif) && <p>{t("Gain approximatif : une partie du build n'est pas encore traduite.")}</p>}
      </div>
    </div>
  );
}

/** Un objet en vente comparé au craft : retenu dans la répartition, ou meilleur achat trouvé. */
function LigneAchat({
  a,
  format,
  retenu,
}: {
  a: GearBudgetBuy;
  format: (v: number | null | undefined) => string;
  retenu: boolean;
}) {
  const prix = t("{montant} {devise}", { montant: a.montant, devise: a.devise });
  return (
    <div className="space-y-0.5">
      <p className={`text-xs ${retenu ? "text-text-primary" : "text-text-subtle"}`}>
        {retenu
          ? t("Acheter {objet} ({base}) : {prix}, soit {cout}", { objet: a.objet, base: a.base, prix, cout: format(a.prix) })
          : t("En vente : {objet} ({base}), {prix}, soit {cout}", { objet: a.objet, base: a.base, prix, cout: format(a.prix) })}
        <span className={retenu ? "font-semibold text-signal-gain" : ""}> · {t("Gain {gain}", { gain: formatGain(a.gain) })}</span>
        <span className="text-text-subtle">
          {" "}
          ({a.gainDps !== null && `DPS ${formatGain(a.gainDps)}, `}EHP {formatGain(a.gainEhp)})
        </span>
        {a.vendeur && <span className="text-text-subtle"> · {t("vendeur {nom}", { nom: a.vendeur })}</span>}
        {a.instant && <span className="text-text-subtle"> · {t("achat instantané")}</span>}
      </p>
      {retenu && a.lignes.length > 0 && <p className="text-xs text-text-subtle">{a.lignes.join(" ; ")}</p>}
    </div>
  );
}
