import { t } from "@augur/ui";
import { useContext, useEffect, useState } from "react";
import {
  commands,
  isAppError,
  isTauri,
  type CraftProposalPoe1 as Proposal,
  type CraftProposedPoe1,
  type GapItem,
} from "../bridge";
import { AFFICHAGE_CHAOS, AffichagePoe1Context, formatPoe1, useCoutPoe1 } from "./devisePoe1";
import { coursPoe1 } from "./deviseBudget";
import { ConversionBudget, DeviseBudgetSelect, useBudgetSaisi } from "./DeviseBudgetSelect";
import { formatChanceBudget } from "./forge";
import { craftSlots, formatGain, pobSlotLabel, readBudget } from "./gap";
import { InfoAction } from "./retours";

const btn = "rounded-chip px-3 py-1.5 text-sm font-semibold disabled:opacity-50";
const btnPrimary = `${btn} bg-accent text-accent-ink hover:bg-accent-strong`;
const btnSecondary = `${btn} border border-ink-600 text-text-primary hover:bg-ink-800`;
const champ =
  "min-w-0 rounded-chip border border-ink-700 bg-ink-950 px-2 py-1.5 text-sm text-text-primary placeholder:text-text-subtle";
const message = (err: unknown) => (isAppError(err) ? err.message : String(err));

/**
 * Craft proposé selon budget (PoE 1) : pour un emplacement et un budget (Chaos ou Divine, la
 * monnaie d'affichage), les crafts de la Forge PoE 1 qui rapprochent l'objet porté de celui de la
 * cible, classés par gain espéré (gain mesuré par Path of Building PoE 1).
 */
export function CraftProposalPoe1({ items }: { items: GapItem[] }) {
  const slots = craftSlots(items);
  const { affichage } = useContext(AffichagePoe1Context);
  const [slot, setSlot] = useState<string>(slots[0]?.slot ?? "");
  const [saisie, setSaisie] = useState("100");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [info, setInfo] = useState<string | null>(null);
  const [result, setResult] = useState<Proposal | null>(null);
  const monnaie = useBudgetSaisi("poe1", coursPoe1(affichage), affichage.devise);

  useEffect(() => {
    if (!isTauri()) return;
    void commands
      .getSettings()
      .then((s) => {
        // Budget de la recherche d'upgrades, s'il est dans la monnaie de saisie.
        const b = s.poe1?.upgradeBudget;
        const devise = s.poe1?.upgradeBudgetCurrency === "divine" ? "divine" : "chaos";
        if (b && b > 0 && devise === monnaie.devise) setSaisie(String(b));
      })
      .catch(() => undefined);
    // Lu une fois à l'ouverture : la saisie appartient ensuite au joueur.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    if (!slots.some((s) => s.slot === slot)) setSlot(slots[0]?.slot ?? "");
  }, [slots, slot]);

  if (slots.length === 0) return null;
  const budget = monnaie.versCalcul(readBudget(saisie));

  async function proposer() {
    if (budget === null || !slot) return;
    setBusy(true);
    setError(null);
    setInfo(null);
    setResult(null);
    try {
      setResult(await commands.proposeCraftPoe1(slot, budget));
    } catch (err) {
      setError(message(err));
    } finally {
      setBusy(false);
    }
  }

  async function suivre(c: CraftProposedPoe1) {
    setError(null);
    setInfo(null);
    try {
      await commands.followProposedCraftPoe1(c.demande);
      setInfo(t("Plan suivi dans la Forge : copie l'objet en jeu (Ctrl+Alt+C) et l'overlay donne l'étape suivante."));
    } catch (err) {
      setError(message(err));
    }
  }

  async function acheter() {
    setError(null);
    try {
      await commands.openTargetSearch(slot);
    } catch (err) {
      setError(message(err));
    }
  }

  return (
    <div className="space-y-3 border-t border-ink-800 pt-3">
      <h3 className="font-semibold text-text-primary">{t("Craft proposé selon budget")}</h3>
      <p className="text-xs text-text-subtle">
        {t("Augur part de l'objet porté et cherche les crafts qui le rapprochent de l'objet de la cible, avec la chance de finir dans ton budget et le gain de DPS et d'EHP.")}
      </p>
      <div className="flex flex-wrap items-center gap-2">
        <select value={slot} onChange={(e) => setSlot(e.target.value)} aria-label={t("Emplacement")} className={champ}>
          {slots.map((s) => (
            <option key={s.slot} value={s.slot}>
              {pobSlotLabel(s.slot)}
            </option>
          ))}
        </select>
        <input
          inputMode="decimal"
          value={saisie}
          onChange={(e) => setSaisie(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && void proposer()}
          aria-label={t("Budget")}
          className={`${champ} w-24`}
        />
        <DeviseBudgetSelect b={monnaie} className={champ} />
        <button type="button" onClick={() => void proposer()} disabled={busy || budget === null} className={btnPrimary}>
          {busy ? t("Calcul…") : t("Proposer")}
        </button>
        <button type="button" onClick={() => void acheter()} className={btnSecondary}>
          {t("Ou acheter")}
        </button>
      </div>
      <ConversionBudget b={monnaie} montant={budget} format={(v) => formatPoe1(v, AFFICHAGE_CHAOS)} />
      {busy && (
        <p className="text-xs text-text-subtle">
          {t("Un plan de Forge par candidat, puis chaque objet essayé par Path of Building : quelques secondes.")}
        </p>
      )}
      {error && <p className="text-xs text-signal-loss">{error}</p>}
      {info && <InfoAction texte={info} />}
      {result && <Resultat p={result} onSuivre={(c) => void suivre(c)} />}
    </div>
  );
}

function Resultat({ p, onSuivre }: { p: Proposal; onSuivre: (c: CraftProposedPoe1) => void }) {
  const formatC = useCoutPoe1();
  return (
    <div className="space-y-2">
      <p className="text-xs text-text-subtle">
        {t("Depuis {objet} ({base}, niveau d'objet {ilvl}), budget {budget}.", {
          objet: p.objet,
          base: p.influence ? `${p.base}, ${p.influence.replace("+", " + ")}` : p.base,
          ilvl: p.ilvl,
          budget: formatC(p.budget),
        })}
      </p>
      {p.crafts.length === 0 ? (
        <p className="text-signal-warn">
          {t("Aucun craft n'a une chance sur deux de finir avec ce budget.")}
          {p.moinsCher !== null && ` ${t("Le moins cher demande environ {cout}.", { cout: formatC(p.moinsCher) })}`}
        </p>
      ) : (
        <ol className="space-y-2">
          {p.crafts.map((c, i) => (
            <li key={i} className="space-y-1 rounded-panel border border-ink-800 bg-ink-950 px-3 py-2">
              <ul className="space-y-0.5">
                {c.mods.map((m) => (
                  <li key={m.cible} className="text-text-primary">
                    {m.remplace
                      ? t("{actuel} → {minimum} ou mieux", { actuel: m.remplace, minimum: m.minimum })
                      : t("Ajouter {minimum} ou mieux", { minimum: m.minimum })}
                  </li>
                ))}
              </ul>
              <p className="text-xs text-text-muted">
                {t("Coût moyen {cout}", { cout: formatC(c.coutMoyen) })}
                {c.chanceBudget !== null && ` · ${t("{chance} de finir dans le budget", { chance: formatChanceBudget(c.chanceBudget) })}`}
              </p>
              <p className="text-xs">
                <span className="font-semibold text-signal-gain">{t("Gain {gain}", { gain: formatGain(c.gain) })}</span>
                <span className="text-text-subtle">
                  {" "}
                  ({c.gainDps !== null && `DPS ${formatGain(c.gainDps)}, `}EHP {formatGain(c.gainEhp)})
                </span>
              </p>
              {c.premiereEtape && (
                <p className="text-xs text-text-subtle">{t("Première étape : {etape}", { etape: c.premiereEtape })}</p>
              )}
              {c.peutAbimer && (
                <p className="text-xs text-signal-warn">
                  {t("Le plan peut retirer des mods de l'objet ou repartir d'une base neuve s'il rate.")}
                </p>
              )}
              <button type="button" onClick={() => onSuivre(c)} className={btnSecondary}>
                {t("Suivre dans la Forge")}
              </button>
            </li>
          ))}
        </ol>
      )}
      <div className="space-y-0.5 text-xs text-text-subtle">
        {p.atteints.length > 0 && <p>{t("Déjà atteints (gardés par le plan) : {mods}", { mods: p.atteints.join(", ") })}</p>}
        {p.horsBase.length > 0 && <p>{t("Impossibles sur cette base : {mods}", { mods: p.horsBase.join(", ") })}</p>}
        {p.nonReconnus.length > 0 && (
          <p>{t("Lignes de l'objet non reconnues, comptées comme des mods sans intérêt : {mods}", { mods: p.nonReconnus.join(", ") })}</p>
        )}
        {p.ilvlSuppose && <p>{t("Niveau d'objet absent de l'export : {ilvl} supposé.", { ilvl: p.ilvl })}</p>}
        {p.gainInconnu && <p>{t("Path of Building n'a pas pu essayer certains objets : leur gain est compté nul.")}</p>}
      </div>
    </div>
  );
}
