import { t } from "@augur/ui";
import { useContext, useEffect, useState } from "react";
import { commands, isAppError, isTauri, on, type CraftProposal as Proposal, type CraftProposed, type CraftSlot, type GapItem } from "../bridge";
import { AffichageContext, AFFICHAGE_EX, formatCout, useCout } from "./devise";
import { coursPoe2 } from "./deviseBudget";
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

/** Emplacement proposé dans la liste. */
type Choix = { slot: string; label: string };

/**
 * Craft proposé selon budget (PoE 2) : pour un emplacement et un budget (Exalted,
 * Chaos ou Divine, ramené en Exalted au cours du marché), les crafts qui rapprochent l'objet porté de celui de la cible,
 * classés par gain espéré.
 */
export function CraftProposal({ items }: { items: GapItem[] }) {
  const slots = craftSlots(items).map((s) => ({ slot: s.slot, label: pobSlotLabel(s.slot) }));
  return (
    <div className="border-t border-ink-800 pt-3">
      <h3 className="mb-3 font-semibold text-text-primary">{t("Craft proposé selon budget")}</h3>
      <Formulaire
        slots={slots}
        target
        intro={t("Augur part de l'objet porté et cherche les crafts qui le rapprochent de l'objet de la cible, avec la chance de finir dans ton budget et le gain de DPS et d'EHP.")}
      />
    </div>
  );
}

/**
 * Craft proposé sans personnage cible (lot 2) : les mods de la base qui
 * rapportent le plus de DPS et d'EHP au personnage actuel, et « Ou acheter »
 * ouvre la recherche d'upgrades de l'emplacement avec le même budget.
 */
export function CraftProposalFree() {
  const [slots, setSlots] = useState<CraftSlot[] | null>(null);

  useEffect(() => {
    if (!isTauri()) {
      setSlots([]);
      return;
    }
    const charger = () =>
      void commands
        .getCraftSlots()
        .then(setSlots)
        .catch(() => setSlots([]));
    charger();
    const unlisten = on.characterChanged(charger);
    return () => void unlisten.then((f) => f());
  }, []);

  if (slots === null) return null;
  if (slots.length === 0) {
    return (
      <p className="text-sm text-text-subtle">
        {t("Importe ton personnage : Augur proposera des crafts pour ses objets, sans personnage cible.")}
      </p>
    );
  }
  return (
    <Formulaire
      slots={slots.map((s) => ({ slot: s.emplacement, label: `${pobSlotLabel(s.emplacement)} · ${s.objet}` }))}
      target={false}
      intro={t("Sans personnage cible : Augur essaie les mods de la base de l'objet porté, garde ceux qui rapportent le plus de DPS et d'EHP, et donne la chance de finir le craft dans ton budget.")}
    />
  );
}

function Formulaire({ slots, target, intro }: { slots: Choix[]; target: boolean; intro: string }) {
  const [slot, setSlot] = useState<string>(slots[0]?.slot ?? "");
  const [saisie, setSaisie] = useState("50");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [info, setInfo] = useState<string | null>(null);
  const [result, setResult] = useState<Proposal | null>(null);
  const { affichage } = useContext(AffichageContext);
  const monnaie = useBudgetSaisi("poe2", coursPoe2(affichage));

  useEffect(() => {
    if (!isTauri()) return;
    void commands
      .getSettings()
      .then((s) => {
        // Budget de la recherche d'upgrades, s'il est dans la monnaie de saisie.
        const devise = s.upgradeBudgetCurrency ?? "exalt";
        if (s.upgradeBudget && s.upgradeBudget > 0 && devise === monnaie.devise) setSaisie(String(s.upgradeBudget));
      })
      .catch(() => undefined);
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
      setResult(await commands.proposeCraft(slot, budget, target));
    } catch (err) {
      setError(message(err));
    } finally {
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

  async function acheter() {
    setError(null);
    try {
      if (target) await commands.openTargetSearch(slot);
      else await commands.openSlotUpgradeSearch(slot, budget);
    } catch (err) {
      setError(message(err));
    }
  }

  return (
    <div className="space-y-3">
      <p className="text-xs text-text-subtle">{intro}</p>
      <div className="flex flex-wrap items-center gap-2">
        <select value={slot} onChange={(e) => setSlot(e.target.value)} aria-label={t("Emplacement")} className={champ}>
          {slots.map((s) => (
            <option key={s.slot} value={s.slot}>
              {s.label}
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
      <ConversionBudget b={monnaie} montant={budget} format={(v) => formatCout(v, AFFICHAGE_EX)} />
      {busy && <p className="text-xs text-text-subtle">{t("Un plan de Forge par candidat : quelques secondes.")}</p>}
      {error && <p className="text-xs text-signal-loss">{error}</p>}
      {info && <InfoAction texte={info} />}
      {result && <Resultat p={result} onSuivre={(c) => void suivre(c)} />}
    </div>
  );
}

function Resultat({ p, onSuivre }: { p: Proposal; onSuivre: (c: CraftProposed) => void }) {
  const formatEx = useCout();
  return (
    <div className="space-y-2">
      <p className="text-xs text-text-subtle">
        {t("Depuis {objet} ({base}, niveau d'objet {ilvl}), budget {budget}.", {
          objet: p.objet,
          base: p.base,
          ilvl: p.ilvl,
          budget: formatEx(p.budget),
        })}
      </p>
      {p.crafts.length === 0 ? (
        <p className="text-signal-warn">
          {t("Aucun craft n'a une chance sur deux de finir avec ce budget.")}
          {p.moinsCher !== null && ` ${t("Le moins cher demande environ {cout}.", { cout: formatEx(p.moinsCher) })}`}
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
                {t("Coût moyen {cout}", { cout: formatEx(c.coutMoyen) })}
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
        {!p.dpsCalcule && <p>{t("Augur ne calcule pas le DPS de cette compétence : seul l'EHP compte.")}</p>}
        {p.approximatif && <p>{t("Gain approximatif : une partie du build n'est pas encore traduite.")}</p>}
      </div>
    </div>
  );
}
