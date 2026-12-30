import { t } from "@augur/ui";
import { useEffect, useState } from "react";
import {
  commands,
  isAppError,
  isTauri,
  type GapItem,
  type GeneratedModDropped,
  type GeneratedVariant,
  type GeneratedVariantPoe1,
} from "../bridge";
import { ConversionBudget, DeviseBudgetSelect } from "./DeviseBudgetSelect";
import { useOutilsCraft, type Generation, type JeuCraft, type OutilsCraft } from "./craftJeu";
import { formatChanceBudget } from "./forge";
import { formatGain, generationSlots, pobSlotLabel, readBudget } from "./gap";
import { InfoAction } from "./retours";

const btn = "rounded-chip px-3 py-1.5 text-sm font-semibold disabled:opacity-50";
const btnPrimary = `${btn} bg-accent text-accent-ink hover:bg-accent-strong`;
const btnSecondary = `${btn} border border-ink-600 text-text-primary hover:bg-ink-800`;
const champ =
  "min-w-0 rounded-chip border border-ink-700 bg-ink-950 px-2 py-1.5 text-sm text-text-primary placeholder:text-text-subtle";
const message = (err: unknown) => (isAppError(err) ? err.message : String(err));

/** Départ choisi : base de la cible, autre base de la même classe, ou dernier objet copié. */
const CIBLE = "";
const COPIE = "__copie__";

type Variante = GeneratedVariant | GeneratedVariantPoe1;

/** Pourquoi un mod de la cible n'est pas dans l'objet généré. */
export function raisonEcart(e: GeneratedModDropped): string {
  if (e.raison === "horsBase") return t("impossible sur cette base");
  if ("exclusion" in e.raison) return t("s'exclut avec « {mod} »", { mod: e.raison.exclusion.avec });
  const { prefixe, maximum } = e.raison.tropDeMods;
  return prefixe
    ? t("plus de {n} préfixes : la base n'en porte pas plus", { n: maximum })
    : t("plus de {n} suffixes : la base n'en porte pas plus", { n: maximum });
}

/**
 * Craft généré depuis la cible (PoE 2) : l'objet de la cible en entier, depuis
 * une base neuve (ou un objet copié), avec le plan Forge, son coût et sa chance
 * de finir dans le budget. La cible irréaliste est ramenée à la variante
 * faisable la plus proche.
 */
export function CraftGeneration({ items, game = "poe2" }: { items: GapItem[]; game?: JeuCraft }) {
  const outils = useOutilsCraft(game);
  const slots = generationSlots(items);
  const [slot, setSlot] = useState<string>(slots[0]?.slot ?? "");
  const [saisie, setSaisie] = useState(outils.budgetParDefaut);
  const [ilvl, setIlvl] = useState("");
  const [depart, setDepart] = useState<string>(CIBLE);
  const [bases, setBases] = useState<{ id: string; nom: string; classe: string }[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [info, setInfo] = useState<string | null>(null);
  const [result, setResult] = useState<Generation | null>(null);

  useEffect(() => {
    if (!isTauri()) return;
    if (game === "poe2")
      void commands
        .getSettings()
        .then((s) => {
          const devise = s.upgradeBudgetCurrency ?? "exalt";
          if (s.upgradeBudget && s.upgradeBudget > 0 && devise === outils.monnaie.devise) setSaisie(String(s.upgradeBudget));
        })
        .catch(() => undefined);
    void outils
      .bases()
      .then(setBases)
      .catch(() => undefined);
    // Lu une fois par jeu : la saisie appartient ensuite au joueur.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [game]);

  useEffect(() => {
    if (!slots.some((s) => s.slot === slot)) setSlot(slots[0]?.slot ?? "");
  }, [slots, slot]);

  if (slots.length === 0) return null;
  const budget = outils.monnaie.versCalcul(readBudget(saisie));
  const niveau = ilvl.trim() === "" ? null : Number.parseInt(ilvl, 10);
  const niveauValide = niveau === null || (Number.isInteger(niveau) && niveau >= 1 && niveau <= 100);
  // Bases de la même classe, connues une fois la classe de la cible lue (premier calcul).
  const memeClasse = result ? bases.filter((b) => b.classe === result.classe) : [];

  function changerEmplacement(s: string) {
    setSlot(s);
    setDepart(CIBLE);
    setResult(null);
  }

  async function generer() {
    if (budget === null || !slot || !niveauValide) return;
    setBusy(true);
    setError(null);
    setInfo(null);
    try {
      setResult(
        await outils.generer(slot, budget, {
          ilvl: niveau,
          baseId: depart === CIBLE || depart === COPIE ? null : depart,
          fromCopied: depart === COPIE,
        }),
      );
    } catch (err) {
      setResult(null);
      setError(message(err));
    } finally {
      setBusy(false);
    }
  }

  async function suivre(v: Variante) {
    setError(null);
    setInfo(null);
    try {
      await outils.suivre(v.demande);
      setInfo(t("Plan suivi dans la Forge : copie l'objet en jeu (Ctrl+Alt+C) et l'overlay donne l'étape suivante."));
    } catch (err) {
      setError(message(err));
    }
  }

  async function acheterBase() {
    if (!result) return;
    setError(null);
    try {
      await outils.acheterBase(result.baseId, result.ilvl);
    } catch (err) {
      setError(message(err));
    }
  }

  async function acheterObjet() {
    setError(null);
    try {
      await commands.openTargetSearch(slot);
    } catch (err) {
      setError(message(err));
    }
  }

  return (
    <div className="space-y-3 border-t border-ink-800 pt-3">
      <h3 className="font-semibold text-text-primary">{t("Craft généré depuis la cible")}</h3>
      <p className="text-xs text-text-subtle">
        {t("Augur génère l'objet de la cible en entier, depuis une base neuve ou ton objet copié : plan de Forge, coût, chance de finir dans ton budget. Une cible impossible est ramenée à la version faisable la plus proche.")}
      </p>
      <div className="flex flex-wrap items-center gap-2">
        <select value={slot} onChange={(e) => changerEmplacement(e.target.value)} aria-label={t("Emplacement")} className={champ}>
          {slots.map((s) => (
            <option key={s.slot} value={s.slot}>
              {pobSlotLabel(s.slot)}
            </option>
          ))}
        </select>
        <select value={depart} onChange={(e) => setDepart(e.target.value)} aria-label={t("Départ")} className={champ}>
          <option value={CIBLE}>{t("Base de la cible")}</option>
          {memeClasse.map((b) => (
            <option key={b.id} value={b.id}>
              {b.nom}
            </option>
          ))}
          <option value={COPIE}>{t("Mon objet copié (Ctrl+Alt+C)")}</option>
        </select>
        <input
          inputMode="numeric"
          value={ilvl}
          onChange={(e) => setIlvl(e.target.value)}
          placeholder={t("ilvl auto")}
          aria-label={t("Niveau d'objet")}
          className={`${champ} w-20`}
        />
        <input
          inputMode="decimal"
          value={saisie}
          onChange={(e) => setSaisie(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && void generer()}
          aria-label={t("Budget")}
          className={`${champ} w-24`}
        />
        <DeviseBudgetSelect b={outils.monnaie} className={champ} />
        <button type="button" onClick={() => void generer()} disabled={busy || budget === null || !niveauValide} className={btnPrimary}>
          {busy ? t("Calcul…") : t("Générer")}
        </button>
        <button type="button" onClick={() => void acheterObjet()} className={btnSecondary}>
          {t("Ou acheter l'objet")}
        </button>
      </div>
      <ConversionBudget b={outils.monnaie} montant={budget} format={outils.formatBase} />
      {busy && <p className="text-xs text-text-subtle">{t("Un plan de Forge pour l'objet complet et ses versions allégées : quelques secondes.")}</p>}
      {error && <p className="text-xs text-signal-loss">{error}</p>}
      {info && <InfoAction texte={info} />}
      {result && (
        <Resultat g={result} outils={outils} onSuivre={(v) => void suivre(v)} onAcheterBase={() => void acheterBase()} />
      )}
    </div>
  );
}

function Resultat({
  g,
  outils,
  onSuivre,
  onAcheterBase,
}: {
  g: Generation;
  outils: OutilsCraft;
  onSuivre: (v: Variante) => void;
  onAcheterBase: () => void;
}) {
  const formatEx = outils.format;
  const dpsCalcule = "dpsCalcule" in g ? g.dpsCalcule : true;
  const approximatif = "approximatif" in g ? g.approximatif : false;
  const gainInconnu = "gainInconnu" in g ? g.gainInconnu : false;
  const tient = g.complet !== null && g.allegees.length === 0 && (g.complet.chanceBudget ?? 0) >= 0.5;
  return (
    <div className="space-y-2">
      <div className="flex flex-wrap items-center gap-2">
        <p className="text-xs text-text-subtle">
          {g.depuisObjet
            ? t("Depuis ton objet copié ({base}, niveau d'objet {ilvl}), budget {budget}.", { base: g.base, ilvl: g.ilvl, budget: formatEx(g.budget) })
            : t("Depuis une base {base} neuve, niveau d'objet {ilvl}, budget {budget}.", { base: g.base, ilvl: g.ilvl, budget: formatEx(g.budget) })}
        </p>
        {!g.depuisObjet && (
          <button type="button" onClick={onAcheterBase} className={btnSecondary}>
            {t("Acheter la base")}
          </button>
        )}
      </div>

      {!g.realiste && (
        <div className="space-y-0.5 rounded-panel border border-signal-warn/40 px-3 py-2 text-xs">
          <p className="font-semibold text-signal-warn">{t("Cible irréaliste : Augur vise la version faisable la plus proche.")}</p>
          {g.ecartes.map((e) => (
            <p key={e.cible} className="text-text-muted">
              {t("Écarté : {mod} ({raison})", { mod: e.cible, raison: raisonEcart(e) })}
            </p>
          ))}
          {g.mods
            .filter((m) => m.plafonne)
            .map((m) => (
              <p key={m.cible} className="text-text-muted">
                {t("Plafonné par le niveau d'objet : {mod}, au mieux {minimum}", { mod: m.cible, minimum: m.minimum })}
              </p>
            ))}
        </div>
      )}

      <ul className="space-y-0.5">
        {g.mods.map((m) => (
          <li key={m.cible} className="text-text-primary">
            <span className="text-xs text-text-subtle">{m.prefixe ? t("Préfixe") : t("Suffixe")} · </span>
            {t("{minimum} ou mieux", { minimum: m.minimum })}
          </li>
        ))}
      </ul>

      {g.complet ? (
        <Plan v={g.complet} titre={t("Objet complet")} format={formatEx} onSuivre={onSuivre} />
      ) : (
        <p className="text-signal-warn">{t("Forge ne trouve pas de chemin vers l'objet complet sur cette base.")}</p>
      )}

      {!tient && g.allegees.length > 0 && (
        <div className="space-y-2">
          <p className="text-xs font-semibold text-text-muted">{t("Dans ton budget, avec un mod de moins :")}</p>
          {g.allegees.map((v) => (
            <Plan key={v.mods.join("-")} v={v} titre={t("Sans {mods}", { mods: v.sans.join(", ") })} format={formatEx} onSuivre={onSuivre} />
          ))}
        </div>
      )}
      {!tient && g.allegees.length === 0 && g.complet && (
        <p className="text-xs text-signal-warn">{t("Aucune version à un mod de moins n'a une chance sur deux de finir avec ce budget.")}</p>
      )}

      <div className="space-y-0.5 text-xs text-text-subtle">
        {g.porte === null && <p>{t("Rien d'équipé à cet emplacement dans le personnage actuel : pas de gain calculé.")}</p>}
        {g.ilvlSuppose && <p>{t("Niveau d'objet absent de l'export : {ilvl} supposé.", { ilvl: g.ilvl })}</p>}
        {"influence" in g && g.influence && <p>{t("Influence de la cible reprise : {influence}", { influence: g.influence })}</p>}
        {gainInconnu && <p>{t("Path of Building n'a pas pu essayer certains objets : gain inconnu.")}</p>}
        {g.porte !== null && !dpsCalcule && <p>{t("Augur ne calcule pas le DPS de cette compétence : seul l'EHP compte.")}</p>}
        {approximatif && <p>{t("Coût ou gain approximatif (poids estimés, autre base que l'objet porté, build en partie traduit).")}</p>}
      </div>
    </div>
  );
}

function Plan({
  v,
  titre,
  format: formatEx,
  onSuivre,
}: {
  v: Variante;
  titre: string;
  format: (v: number | null | undefined) => string;
  onSuivre: (v: Variante) => void;
}) {
  return (
    <div className="space-y-1 rounded-panel border border-ink-800 bg-ink-950 px-3 py-2">
      <p className="text-sm font-semibold text-text-primary">{titre}</p>
      <p className="text-xs text-text-muted">
        {t("Coût moyen {cout}", { cout: formatEx(v.coutMoyen) })}
        {v.coutP90 !== null && ` · ${t("9 fois sur 10 au plus {cout}", { cout: formatEx(v.coutP90) })}`}
        {v.chanceBudget !== null && ` · ${t("{chance} de finir dans le budget", { chance: formatChanceBudget(v.chanceBudget) })}`}
      </p>
      {v.gain !== null && (
        <p className="text-xs">
          <span className="font-semibold text-signal-gain">{t("Gain {gain}", { gain: formatGain(v.gain) })}</span>
          <span className="text-text-subtle">
            {" "}
            ({v.gainDps !== null && `DPS ${formatGain(v.gainDps)}, `}EHP {formatGain(v.gainEhp)})
          </span>
        </p>
      )}
      {v.premiereEtape && <p className="text-xs text-text-subtle">{t("Première étape : {etape}", { etape: v.premiereEtape })}</p>}
      <button type="button" onClick={() => onSuivre(v)} className={btnSecondary}>
        {t("Suivre dans la Forge")}
      </button>
    </div>
  );
}
