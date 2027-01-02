import { nt, StatePanel, t } from "@augur/ui";
import { useCallback, useContext, useEffect, useMemo, useRef, useState } from "react";
import { Chiffre, ErreurChargement, Skeleton, useNotifier, useSuppressionDifferee } from "./retours";
import {
  commands,
  DEFAULT_LEAGUE,
  isAppError,
  isTauri,
  on,
  type ForgeAffix,
  type ForgeAffixes,
  type ForgeFinitionOptions,
  type ForgeBase,
  type ForgeBuySearch,
  type ForgeCatalogueEntry,
  type ForgeHistory,
  type ForgeHistoryEntry,
  type ForgePlanRequest,
  type ForgePlanResult,
  type ForgePrices,
  type ForgeSlot,
  type ForgeStartItem,
  type ForgeTracking,
  type ForgeNature,
  type ForgeOrigine,
  type ForgeWanted,
} from "../bridge";
import {
  SLOT_LABEL,
  agePrixAnciens,
  chanceSousBudget,
  basesParClasse,
  cleAffixe,
  comparerAchat,
  dateReleve,
  avecNature,
  nomsVoulus,
  NATURE_LABEL,
  ORIGINE_LABEL,
  ORIGINES,
  libelleOrigine,
  origineAffixe,
  originesPresentes,
  deviseSaisie,
  decrireEtat,
  etapes,
  formatCount,
  formatEx,
  formatPercent,
  libelleCourt,
  lirePrix,
  nomClasse,
  peutAjouter,
  exclusPar,
  conflitsVoulus,
  texteFlux,
  versExalts,
} from "./forge";
import { BudgetChance, PrixAnciens } from "./BudgetChance";
import { BilanStockVue, garderStock, lireStock, StockSaisie, stockDemande, type Stock } from "./StockForge";
import { DecisionTree } from "./DecisionTree";
import { RechercheBase } from "./RechercheBase";
import { AffichageContext, useCout } from "./devise";

const btn =
  "rounded-chip px-3 py-1.5 text-sm font-semibold disabled:opacity-50";
const btnPrimary = `${btn} bg-accent text-accent-ink hover:bg-accent-strong`;
const btnSecondary = `${btn} border border-ink-600 text-text-primary hover:bg-ink-800`;
const input =
  "rounded-chip border border-ink-700 bg-ink-950 px-2 py-1 text-xs text-text-primary placeholder:text-text-subtle";
const TOUT_TIER = 255;
/** Exclut toutes les Essences d'un calcul (même identifiant côté Rust). */
const ESSENCES = "essences";
/** Bases neuves en réserve dans le stock « Je n'ai que… » (même identifiant côté Rust). */
const BASE_NEUVE = "base_neuve";
const CLE_STOCK = "augur.forge.stock";
const CLE_MODE_STOCK = "augur.forge.modeStock";

function lireModeStock(): boolean {
  try {
    return localStorage.getItem(CLE_MODE_STOCK) === "1";
  } catch {
    return false;
  }
}

const message = (err: unknown) => (isAppError(err) ? err.message : String(err));

/** Chiffre clé de la bande en haut d'un résultat (comme l'ancienne appli de craft). */
function Stat({
  label,
  value,
  hint,
}: {
  label: string;
  value: string;
  hint?: string;
}) {
  return (
    <div className="border-ink-700 px-4 py-3 [&:not(:last-child)]:border-r">
      <p className="text-xs text-text-subtle">{t(label)}</p>
      <p className="font-display text-xl font-semibold text-accent">
        <Chiffre value={value} sens="neutre" />
      </p>
      {hint && <p className="text-[11px] text-text-subtle">{hint}</p>}
    </div>
  );
}

/** Divine Orb : pas une monnaie de craft, seulement le taux d'affichage des coûts en Divine. */
const DIVINE: ForgeCatalogueEntry = {
  id: "divine",
  nom: nt("Divine Orb (affichage en Divine)"),
  genre: "monnaie",
};

/** Texte sans accents ni majuscules, pour le filtre des mods. */
function normaliser(texte: string): string {
  return texte.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
}

/** Le libellé contient-il tous les mots du filtre (dans n'importe quel ordre) ? */
export function correspondAuFiltre(libelle: string, filtre: string): boolean {
  const mots = normaliser(filtre).split(/\s+/).filter(Boolean);
  if (mots.length === 0) return true;
  const cible = normaliser(libelle);
  return mots.every((m) => cible.includes(m));
}

/** Champ de filtre au-dessus des colonnes de mods (Forge PoE 1 et PoE 2). */
export function AffixFilter({
  value,
  onChange,
  affixes,
  famille = "",
  onFamille,
}: {
  value: string;
  onChange: (v: string) => void;
  /** Mods de la base : les familles présentes deviennent des boutons de filtre. */
  affixes?: ForgeAffix[];
  /** Famille retenue (vide : toutes). */
  famille?: ForgeOrigine | "";
  onFamille?: (f: ForgeOrigine | "") => void;
}) {
  const familles = affixes && onFamille ? originesPresentes(affixes) : [];
  // famille absente de cette base (autre base choisie depuis) : toutes
  const choisie = famille && familles.includes(famille) ? famille : "";
  return (
    <div className="flex flex-wrap items-center gap-2">
      <input
        type="search"
        value={value}
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Escape") onChange("");
        }}
        placeholder={t("Filtrer les mods (ex. life, cold res, spell)…")}
        aria-label={t("Filtrer les mods")}
        className={`${input} w-full max-w-sm`}
      />
      {value && (
        <button
          type="button"
          onClick={() => onChange("")}
          className="text-xs text-accent hover:underline"
        >
          {t("Effacer")}
        </button>
      )}
      {familles.length > 1 && (
        <div
          className="flex flex-wrap items-center gap-1"
          role="group"
          aria-label={t("Famille de mods")}
        >
          {(["", ...familles] as (ForgeOrigine | "")[]).map((f) => (
            <button
              key={f || "toutes"}
              type="button"
              aria-pressed={choisie === f}
              onClick={() => onFamille?.(f)}
              className={`rounded-chip border px-2 py-0.5 text-[11px] ${choisie === f ? "border-accent bg-ink-800 text-text-primary" : "border-ink-700 text-text-subtle hover:bg-ink-800"}`}
            >
              {f ? t(ORIGINE_LABEL[f]) : t("Toutes")}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

/** Couleur du badge de famille d'un mod (couleurs des mods en jeu quand il y en a une). */
const COULEUR_ORIGINE: Record<ForgeOrigine, string> = {
  base: "border-ink-600 text-text-subtle",
  essence: "border-mod-crafted/60 text-mod-crafted",
  desecre: "border-mod-desecrated/60 text-mod-desecrated",
  breach: "border-mod-desecrated/60 text-mod-desecrated",
  conquerant: "border-signal-loss/60 text-signal-loss",
  influence: "border-mod-fractured/60 text-mod-fractured",
  fossile: "border-mod-enchant/60 text-mod-enchant",
  voile: "border-mod-rune/60 text-mod-rune",
};

/** Explication de chaque famille, au survol du badge. */
const AIDE_ORIGINE: Record<ForgeOrigine, string> = {
  base: nt("Mod de la base : tiré au hasard par les monnaies de craft"),
  essence: nt("Posé seulement par une Essence ou un Alloy"),
  desecre: nt(
    "Mod de liche : posé seulement par un os abyssal (Désécration). Poids non mesurés : coût approximatif.",
  ),
  breach: nt(
    "Mod Breach : posé seulement par un Altered Collarbone (Désécration d'un bijou)",
  ),
  conquerant: nt(
    "Mod « Conquerors » : posé seulement par un Bloodvial (Bloodmark puis Reforge, mod fracturé). Poids non mesurés : coût approximatif.",
  ),
  influence: nt("Mod d'influence : tiré seulement sur un objet de cette influence"),
  fossile: nt("Mod de fossile : tiré ou forcé seulement par un fossile"),
  voile: nt("Mod voilé : obtenu seulement en dévoilant un mod voilé (monnaie voilée)"),
};

/** Badge de la famille d'un mod (Base, Essence, Désécré, Breach, Bloodvial, influence…). */
function BadgeOrigine({ a, essenceHint }: { a: ForgeAffix; essenceHint: string }) {
  const o = origineAffixe(a);
  return (
    <span
      className={`shrink-0 rounded-chip border px-1 text-[10px] leading-4 ${COULEUR_ORIGINE[o]}`}
      title={t(o === "essence" ? essenceHint : AIDE_ORIGINE[o])}
    >
      {libelleOrigine(a)}
    </span>
  );
}

/** Colonne d'affixes visables (préfixes ou suffixes) avec le tier minimum voulu. */
export function AffixColumn({
  slot,
  affixes,
  voulus,
  onToggle,
  onTier,
  onNature,
  essenceHint = nt("Posé seulement par une Essence ou un Alloy"),
  parCote,
  filtre = "",
  famille = "",
}: {
  slot: ForgeSlot;
  affixes: ForgeAffix[];
  voulus: ForgeWanted[];
  onToggle: (a: ForgeAffix) => void;
  onTier: (a: ForgeAffix, tier: number) => void;
  /** Nature exigée du mod voulu ; sans ce rappel, aucun choix de nature n'est proposé. */
  onNature?: (a: ForgeAffix, nature: ForgeNature | undefined) => void;
  essenceHint?: string;
  /** Mods voulus au plus par côté (3 par défaut). */
  parCote?: number;
  /** Mots cherchés dans le libellé ; les mods cochés restent toujours affichés. */
  filtre?: string;
  /** Famille retenue (vide : toutes) ; les mods cochés restent toujours affichés. */
  famille?: ForgeOrigine | "";
}) {
  // familles dans l'ordre du filtre (Base d'abord) : la part d'un mod de liche ou « Conquerors » se
  // lit dans son propre pool, elle ne se compare pas à celle d'un mod de la base
  const liste = affixes
    .filter((a) => a.slot === slot)
    .map((a, i) => ({ a, i, r: ORIGINES.indexOf(origineAffixe(a)) }))
    .sort((x, y) => x.r - y.r || x.i - y.i)
    .map((x) => x.a);
  // famille absente de cette base (autre base choisie depuis) : toutes
  if (famille && !affixes.some((a) => origineAffixe(a) === famille)) famille = "";
  const visibles =
    filtre.trim() || famille
      ? liste.filter(
          (a) =>
            voulus.some((v) => cleAffixe(v) === cleAffixe(a)) ||
            (correspondAuFiltre(a.libelle, filtre) &&
              (!famille || origineAffixe(a) === famille)),
        )
      : liste;
  return (
    <div className="min-w-0">
      <p className="mb-1 text-xs font-semibold text-text-muted">
        {t(SLOT_LABEL[slot])}{" "}
        <span className="font-normal text-text-subtle">
          ({visibles.length === liste.length ? liste.length : `${visibles.length}/${liste.length}`})
        </span>
      </p>
      {visibles.length === 0 && (
        <p className="px-1.5 text-xs text-text-subtle">
          {filtre.trim()
            ? t("Aucun mod ne correspond à « {filtre} ».", { filtre: filtre.trim() })
            : t("Aucun mod de cette famille de ce côté.")}
        </p>
      )}
      <ul className="max-h-72 space-y-0.5 overflow-y-auto pr-1">
        {visibles.map((a) => {
          const w = voulus.find((v) => cleAffixe(v) === cleAffixe(a));
          // Voulu coché qui partage un groupe d'exclusion : non coché, l'affixe est grisé ; déjà coché
          // (plan repris, autre base), le conflit est signalé sur la ligne.
          const exclu = exclusPar(affixes, voulus, a);
          const libre =
            Boolean(w) || (!exclu && peutAjouter(affixes, voulus, a, parCote));
          const raison = exclu
            ? t(
                "Incompatible avec « {mod} », déjà coché : même groupe d'exclusion, un objet ne peut pas porter les deux.",
                { mod: libelleCourt(exclu.libelle) },
              )
            : undefined;
          const natureVisible =
            Boolean(w && onNature) && (a.natures?.length ?? 0) > 0;
          return (
            <li
              key={cleAffixe(a)}
              className={`flex flex-wrap items-center gap-x-2 gap-y-0.5 rounded-chip px-1.5 py-0.5 text-xs ${w ? (exclu ? "bg-ink-800 ring-1 ring-signal-loss/70" : "bg-ink-800") : ""} ${!w && exclu ? "opacity-45" : ""}`}
              title={raison}
            >
              <input
                type="checkbox"
                checked={Boolean(w)}
                disabled={!libre}
                onChange={() => onToggle(a)}
                className="accent-[var(--color-accent)]"
                aria-label={a.libelle}
                title={raison}
              />
              <span
                className={`min-w-0 flex-1 truncate ${w ? "text-text-primary" : exclu ? "text-text-subtle line-through decoration-text-subtle/60" : "text-text-muted"}`}
                title={raison ?? a.libelle}
              >
                {w && exclu && (
                  <span className="mr-1 text-signal-loss" aria-hidden>
                    ⚠
                  </span>
                )}
                {libelleCourt(a.libelle)}
              </span>
              <BadgeOrigine a={a} essenceHint={essenceHint} />
              {w ? (
                <div
                  className={
                    natureVisible ? "flex basis-full gap-1 pl-5" : "contents"
                  }
                >
                <select
                  value={w.maxTier}
                  onChange={(e) => onTier(a, Number(e.target.value))}
                  className={`${input} py-0`}
                  aria-label={t("Tier minimum")}
                >
                  <option value={TOUT_TIER}>{t("tout tier")}</option>
                  {a.paliers.map((p) => (
                    <option key={p.tier} value={p.tier}>
                      {t("T{n} ou mieux", { n: p.tier })}
                    </option>
                  ))}
                </select>
              {natureVisible && (
                <select
                  value={w.nature ?? ""}
                  onChange={(e) =>
                    onNature?.(
                      a,
                      (e.target.value || undefined) as ForgeNature | undefined,
                    )
                  }
                  className={`${input} py-0`}
                  aria-label={t("Nature du mod")}
                  title={t(
                    "Nature du mod sur l'objet fini : fracturé (Fracturing Orb ou marquage), désacralisé (os abyssal) ou posé par une Essence",
                  )}
                >
                  <option value="">{t("peu importe")}</option>
                  {a.natures?.map((n) => (
                    <option key={n} value={n}>
                      {t(NATURE_LABEL[n])}
                    </option>
                  ))}
                </select>
              )}
                </div>
              ) : a.part > 0 ? (
                <span
                  className="font-mono text-[11px] text-text-subtle"
                  title={t("Chance d'être le prochain mod de ce côté (parmi les mods de cette famille)")}
                >
                  {formatPercent(a.part)}
                </span>
              ) : null}
            </li>
          );
        })}
      </ul>
    </div>
  );
}

/**
 * Voulus cochés qui s'excluent (même groupe d'exclusion), repris d'un plan enregistré, d'un objet de
 * départ ou d'une autre base : signalés avant le calcul, qui les refuserait.
 */
export function ConflitsVoulus({
  affixes,
  voulus,
}: {
  affixes: ForgeAffix[];
  voulus: ForgeWanted[];
}) {
  const paires = conflitsVoulus(affixes, voulus);
  if (paires.length === 0) return null;
  return (
    <StatePanel
      icon="alert"
      title={t("Affixes voulus incompatibles")}
      variant="warn"
    >
      <ul className="space-y-0.5">
        {paires.map(([a, b]) => (
          <li key={`${cleAffixe(a)}-${cleAffixe(b)}`}>
            {t(
              "« {a} » et « {b} » s'excluent (même groupe d'exclusion) : décoche l'un des deux.",
              { a: libelleCourt(a.libelle), b: libelleCourt(b.libelle) },
            )}
          </li>
        ))}
      </ul>
    </StatePanel>
  );
}

/** Objet de départ lu, avec le texte collé (envoyé tel quel au calcul). */
type Depart<T extends ForgeStartItem = ForgeStartItem> = {
  texte: string;
  objet: T;
};

const RARETE: Record<ForgeStartItem["rarete"], string> = {
  normal: "Normal",
  magic: "Magique",
  rare: "Rare",
};

/**
 * Objet de départ : un objet déjà en possession, copié avec Ctrl+Alt+C en jeu, d'où le plan repart
 * au lieu d'une base neuve (comme dans l'ancienne appli de craft). « Analyser » choisit sa base et son
 * niveau d'objet.
 */
export function StartItemPicker<T extends ForgeStartItem = ForgeStartItem>({
  depart,
  onDepart,
  analyser: lire = (texte) => commands.analyzeForgeItem(texte) as Promise<T>,
}: {
  depart: Depart<T> | null;
  onDepart: (d: Depart<T> | null) => void;
  /** Lecture de l'objet (Forge PoE 1 : sa propre commande) ; par défaut la Forge PoE 2. */
  analyser?: (texte: string) => Promise<T>;
}) {
  const [texte, setTexte] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function analyser() {
    setBusy(true);
    setError(null);
    try {
      onDepart({ texte, objet: await lire(texte) });
    } catch (err) {
      setError(message(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <details className="rounded-panel border border-ink-700 bg-ink-950 px-3 py-2 text-xs">
      <summary className="cursor-pointer text-sm text-text-primary">
        {depart
          ? t("Objet de départ (objet existant)")
          : t("Objet de départ (base neuve)")}
      </summary>
      <div className="mt-2 space-y-2">
        <p className="text-text-subtle">
          {t(
            "Colle le texte d'un objet déjà en ta possession (Ctrl+Alt+C en jeu) pour que le plan reparte de là où tu en es, au lieu d'une base neuve. Laisse vide pour repartir d'une base neuve, comme avant.",
          )}
        </p>
        {depart ? (
          <div className="space-y-1.5">
            <p className="text-text-muted">
              <span className="text-text-primary">{depart.objet.baseNom}</span>{" "}
              {t(RARETE[depart.objet.rarete])}
              {depart.objet.ilvl !== null && (
                <> · {t("niveau {n}", { n: depart.objet.ilvl })}</>
              )}{" "}
              · {t("{n} mod(s)", { n: depart.objet.mods.length })}
            </p>
            {depart.objet.mods.length > 0 && (
              <ul className="space-y-0.5">
                {depart.objet.mods.map((m, i) => (
                  <li key={i} className="flex gap-2">
                    <span className="w-14 shrink-0 text-text-subtle">
                      {m.slot === "prefix" ? t("Préfixe") : t("Suffixe")}
                    </span>
                    <span
                      className={
                        m.reconnu ? "text-text-primary" : "text-text-subtle"
                      }
                    >
                      {m.texte}
                      {m.fracture && (
                        <span className="ml-1 text-accent">
                          {t("(fracturé)")}
                        </span>
                      )}
                      {!m.reconnu && (
                        <span className="ml-1 text-signal-warn">
                          {m.sansPoids
                            ? t("sans probabilité connue : compté comme un mauvais mod")
                            : t("non reconnu : compté comme un mauvais mod")}
                        </span>
                      )}
                    </span>
                  </li>
                ))}
              </ul>
            )}
            <button
              type="button"
              onClick={() => {
                onDepart(null);
                setTexte("");
              }}
              className="rounded-chip border border-ink-600 px-2 py-0.5 text-text-primary hover:bg-ink-800"
            >
              {t("Repartir d'une base neuve")}
            </button>
          </div>
        ) : (
          <>
            <textarea
              rows={5}
              value={texte}
              onChange={(e) => setTexte(e.target.value)}
              placeholder={t("Colle ici le texte de l'objet…")}
              className={`${input} w-full font-mono`}
            />
            <div className="flex items-center gap-2">
              <button
                type="button"
                disabled={busy || !texte.trim()}
                onClick={() => void analyser()}
                className={btnSecondary}
              >
                {busy ? t("Analyse…") : t("Analyser")}
              </button>
              {error && <span className="text-signal-loss">{t(error)}</span>}
            </div>
          </>
        )}
      </div>
    </details>
  );
}

/** Table des prix : corrections du joueur, relevé poe.ninja, valeurs indicatives. */
function PriceTable({
  prices,
  catalogue,
  ligue,
  onReglages,
  onPrices,
}: {
  prices: ForgePrices | null;
  catalogue: ForgeCatalogueEntry[];
  /** Ligue des prix choisie dans Réglages. */
  ligue: string;
  onReglages?: () => void;
  onPrices: (p: ForgePrices) => void;
}) {
  const [edits, setEdits] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [info, setInfo] = useState<string | null>(null);

  if (!prices) return null;
  const invalides = Object.entries(edits).filter(
    ([, v]) => v.trim() !== "" && lirePrix(v) === null,
  );
  const saisies = Object.fromEntries(
    Object.entries(edits)
      .map(([k, v]) => [k, lirePrix(v)] as const)
      .filter((e): e is readonly [string, number] => e[1] !== null),
  );

  async function run(f: () => Promise<ForgePrices>, ok: string) {
    setBusy(true);
    setError(null);
    setInfo(null);
    try {
      onPrices(await f());
      setEdits({});
      setInfo(t(ok));
    } catch (err) {
      setError(message(err));
    } finally {
      setBusy(false);
    }
  }

  const essences = catalogue.filter((e) => e.genre === "essence");
  const ligne = (e: ForgeCatalogueEntry) => {
    const source = prices.sources[e.id] ?? "indicatif";
    const v = edits[e.id];
    return (
      <label key={e.id} className="flex items-center gap-2 py-0.5">
        <span
          className="min-w-0 flex-1 truncate text-text-muted"
          title={t(e.nom)}
        >
          {t(e.nom)}
        </span>
        {source === "joueur" && (
          <span className="text-[10px] uppercase text-accent">
            {t("corrigé")}
          </span>
        )}
        <input
          value={v ?? ""}
          placeholder={
            prices.prix[e.id] === undefined
              ? "?"
              : formatEx(prices.prix[e.id]).replace(" ex", "")
          }
          onChange={(ev) => setEdits({ ...edits, [e.id]: ev.target.value })}
          className={`${input} w-20 text-right font-mono ${v !== undefined && v.trim() !== "" && lirePrix(v) === null ? "border-signal-loss" : ""}`}
          aria-label={t("Prix de {nom} en Exalted", { nom: t(e.nom) })}
        />
      </label>
    );
  };
  const marche = prices.marche;
  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-end gap-2">
        <p className="flex flex-col gap-1 text-xs text-text-subtle">
          {t("Ligue des prix")}
          <span className="py-1.5 text-sm text-text-primary">
            {ligue}
            {onReglages && (
              <button
                type="button"
                onClick={onReglages}
                className="ml-2 text-xs text-accent hover:underline"
              >
                {t("changer dans Réglages")}
              </button>
            )}
          </span>
        </p>
        <button
          type="button"
          disabled={busy}
          onClick={() =>
            void run(
              () => commands.refreshForgePrices(ligue),
              nt("Prix actualisés."),
            )
          }
          className={btnSecondary}
        >
          {t("Actualiser les prix")}
        </button>
        <span className="text-xs text-text-subtle">
          {marche
            ? t("Relevé {ligue} du {date}", {
                ligue: marche.ligue,
                date: dateReleve(marche.releveA),
              }) +
              (marche.manquants.length
                ? ` · ${t("sans cote : {n}", { n: marche.manquants.length })}`
                : "")
            : t("Aucun relevé : valeurs indicatives de septembre 2026.")}
        </span>
      </div>

      <div className="grid grid-cols-2 gap-x-6 gap-y-0.5 text-xs xl:grid-cols-3">
        {[...catalogue.filter((e) => e.genre !== "essence"), DIVINE].map(ligne)}
      </div>
      <details className="text-xs">
        <summary className="cursor-pointer text-text-subtle">
          {t("Essences et Alloys ({n}/{total} avec un prix)", {
            n: essences.filter((e) => prices.prix[e.id] !== undefined).length,
            total: essences.length,
          })}
        </summary>
        <div className="mt-2 grid grid-cols-2 gap-x-6 gap-y-0.5 xl:grid-cols-3">
          {essences.map(ligne)}
        </div>
      </details>

      <div className="flex flex-wrap items-center gap-2">
        <button
          type="button"
          disabled={
            busy || invalides.length > 0 || Object.keys(saisies).length === 0
          }
          onClick={() =>
            void run(
              () => commands.setForgePrices(saisies),
              nt("Prix enregistrés."),
            )
          }
          className={btnPrimary}
        >
          {t("Enregistrer mes prix")}
        </button>
        <button
          type="button"
          disabled={busy || Object.keys(prices.corrections).length === 0}
          onClick={() =>
            void run(
              () => commands.resetForgePrices(),
              nt("Corrections oubliées."),
            )
          }
          className={btnSecondary}
        >
          {t("Oublier mes corrections ({n})", {
            n: Object.keys(prices.corrections).length,
          })}
        </button>
        {info && <span className="text-xs text-signal-gain">{info}</span>}
        {error && <span className="text-xs text-signal-loss">{t(error)}</span>}
      </div>
      <p className="text-xs text-text-subtle">
        {t(
          "Prix en Exalted Orbs. Ta saisie l'emporte sur la cote du marché, qui l'emporte sur les valeurs indicatives. La base neuve et sa revente n'ont pas de cote : saisis-les. Une Essence ou un Alloy sans prix n'est pas proposé dans les plans.",
        )}
      </p>
    </div>
  );
}

/** Plans calculés : rouvrir (nouveau calcul aux prix du moment) ou supprimer. */
function HistoryView({
  historique,
  busy,
  onReopen,
  onDelete,
  masques,
}: {
  historique: ForgeHistory | null;
  busy: boolean;
  /** Entrées en cours de suppression (encore annulables). */
  masques: Set<number>;
  onReopen: (e: ForgeHistoryEntry) => void;
  onDelete: (e: ForgeHistoryEntry) => void;
}) {
  const cout = useCout();
  const entrees = historique?.entrees.filter((e) => !masques.has(e.id)) ?? [];
  if (entrees.length === 0) {
    return (
      <p className="text-xs text-text-subtle">
        {t("Aucun plan calculé pour l'instant : chaque calcul s'ajoute ici.")}
      </p>
    );
  }
  return (
    <div className="space-y-2">
      <table className="w-full text-xs">
        <thead className="text-left text-text-subtle">
          <tr>
            <th className="py-1 font-normal">{t("Base")}</th>
            <th className="font-normal">{t("Affixes voulus")}</th>
            <th className="text-right font-normal">{t("Coût espéré")}</th>
            <th className="text-right font-normal">{t("Calculé le")}</th>
            <th />
          </tr>
        </thead>
        <tbody>
          {entrees.map((e) => (
            <tr key={e.id} className="border-t border-ink-800 align-top">
              <td className="py-1 pr-2 text-text-primary">
                {e.baseNom}{" "}
                <span className="text-text-subtle">
                  {t("(niv. {n})", { n: e.demande.ilvl })}
                </span>
                {historique?.suivi === e.id && (
                  <span className="ml-1 text-[10px] uppercase text-accent">
                    {t("suivi")}
                  </span>
                )}
                {e.demande.objetDepart && (
                  <span
                    className="ml-1 text-[10px] uppercase text-text-subtle"
                    title={t("Calculé depuis un objet déjà en possession")}
                  >
                    {t("objet existant")}
                  </span>
                )}
              </td>
              <td className="py-1 pr-2 text-text-muted">
                {e.labels.map(libelleCourt).join(", ")}
              </td>
              <td className="whitespace-nowrap py-1 pr-2 text-right font-mono text-text-primary">
                {cout(e.cout)}
              </td>
              <td className="whitespace-nowrap py-1 pr-2 text-right text-text-subtle">
                {dateReleve(e.calculeA)}
              </td>
              <td className="whitespace-nowrap py-1 text-right">
                <button
                  type="button"
                  disabled={busy}
                  onClick={() => onReopen(e)}
                  className="rounded-chip border border-ink-600 px-2 py-0.5 text-text-primary hover:bg-ink-800 disabled:opacity-50"
                >
                  {t("Rouvrir")}
                </button>{" "}
                <button
                  type="button"
                  onClick={() => onDelete(e)}
                  className="rounded-chip px-2 py-0.5 text-text-subtle hover:text-signal-loss"
                  aria-label={t("Supprimer le plan {nom}", { nom: e.baseNom })}
                >
                  {t("Supprimer")}
                </button>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      <p className="text-[11px] text-text-subtle">
        {t(
          "Rouvrir recalcule le plan aux prix du moment. Le plan suivi par l'overlay est gardé quand tu fermes Augur.",
        )}
      </p>
    </div>
  );
}

/** Prix d'achat saisi pour une demande, gardé dans le stockage local (rouvrir le plan le retrouve). */
const CLE_ACHAT = "augur.forge.achat:";
function lirePrixAchat(demande: ForgePlanRequest): string {
  try {
    return localStorage.getItem(CLE_ACHAT + JSON.stringify(demande)) ?? "";
  } catch {
    return "";
  }
}
function garderPrixAchat(demande: ForgePlanRequest, v: string) {
  try {
    if (v.trim()) localStorage.setItem(CLE_ACHAT + JSON.stringify(demande), v);
    else localStorage.removeItem(CLE_ACHAT + JSON.stringify(demande));
  } catch {
    // Stockage indisponible : le prix vaut pour cette session.
  }
}

/**
 * « Crafter ou acheter » : le joueur ouvre la recherche de l'objet visé, reporte le prix qu'il y voit,
 * et Forge le compare au coût moyen du plan.
 */
function BuyOrCraft({
  result,
  demande,
}: {
  result: ForgePlanResult;
  demande: ForgePlanRequest;
}) {
  const cout = useCout();
  const { affichage } = useContext(AffichageContext);
  const [saisie, setSaisie] = useState(() => lirePrixAchat(demande));
  const [recherche, setRecherche] = useState<ForgeBuySearch | null>(null);
  const [erreur, setErreur] = useState<string | null>(null);
  const prix = lirePrix(saisie);
  const comparaison =
    prix !== null && prix > 0
      ? comparerAchat(
          result.plan,
          result.depart !== null,
          versExalts(prix, affichage),
        )
      : null;

  async function chercher() {
    setErreur(null);
    try {
      setRecherche(await commands.openForgeBuySearch(demande));
    } catch (e) {
      setErreur(message(e));
    }
  }

  const titre =
    comparaison?.verdict === "crafter"
      ? t("Crafter : environ {montant} d'économie en moyenne", {
          montant: cout(comparaison.ecart),
        })
      : comparaison?.verdict === "acheter"
        ? t("Acheter : environ {montant} d'économie en moyenne", {
            montant: cout(-comparaison.ecart),
          })
        : t("Équivalent : l'écart est trop faible pour trancher");

  return (
    <div className="space-y-2 rounded-panel border border-ink-700 bg-ink-950 p-3 text-xs">
      <div className="flex flex-wrap items-end gap-3">
        <span className="text-sm font-semibold text-text-primary">
          {t("Crafter ou acheter ?")}
        </span>
        <button
          type="button"
          onClick={() => void chercher()}
          className={btnSecondary}
        >
          {t("Chercher l'objet à l'achat")}
        </button>
        <label className="flex items-center gap-2 text-text-subtle">
          {t("Prix d'achat estimé")}
          <input
            value={saisie}
            inputMode="decimal"
            placeholder={t("ex. 150")}
            onChange={(e) => {
              setSaisie(e.target.value);
              garderPrixAchat(demande, e.target.value);
            }}
            className={`${input} w-24 text-right font-mono`}
          />
          <span>{deviseSaisie(affichage)}</span>
        </label>
      </div>
      {recherche && (
        <p className="text-text-subtle">
          {t(
            "Recherche ouverte dans ton navigateur ({n} filtre(s), même base, du moins cher au plus cher). Reporte le prix d'un objet qui te convient.",
            { n: recherche.filtres },
          )}
          {recherche.ignorees.length > 0 && (
            <span className="text-signal-warn">
              {" "}
              {t("Non filtré : {liste} (vérifie-le sur l'annonce).", {
                liste: recherche.ignorees.map(libelleCourt).join(", "),
              })}
            </span>
          )}
        </p>
      )}
      {erreur && <p className="text-signal-warn">{t(erreur)}</p>}
      {saisie.trim() !== "" && (prix === null || prix <= 0) && (
        <p className="text-signal-warn">{t("Saisis un prix positif.")}</p>
      )}
      {comparaison && (
        <div className="space-y-0.5">
          <p
            className={`text-sm font-semibold ${comparaison.verdict === "equivalent" ? "text-text-primary" : "text-accent"}`}
          >
            {titre}
          </p>
          <p className="text-text-muted">
            {result.depart
              ? t(
                  "Craft : {craft} en moyenne depuis ton objet · achat : {achat}.",
                  {
                    craft: cout(comparaison.coutCraft),
                    achat: cout(comparaison.coutCraft + comparaison.ecart),
                  },
                )
              : t(
                  "Craft : {craft} en moyenne, base neuve comprise · achat : {achat}.",
                  {
                    craft: cout(comparaison.coutCraft),
                    achat: cout(comparaison.coutCraft + comparaison.ecart),
                  },
                )}
            {comparaison.chanceCraftMoinsCher !== null &&
              ` ${t("Le craft revient moins cher que l'achat dans {p} des crafts simulés.", { p: formatPercent(comparaison.chanceCraftMoinsCher) })}`}
          </p>
          <p className="text-[11px] text-text-subtle">
            {t(
              "Estimation : le coût du craft dépend des prix de l'onglet Prix, le prix d'achat de ta recherche.",
            )}
          </p>
        </div>
      )}
    </div>
  );
}

/** Résultat d'un calcul : chiffres clés, puis arbre de décision, étapes ou liste de courses. */
function PlanView({
  result,
  demande,
  releveA,
  busy,
  onActualiser,
}: {
  result: ForgePlanResult;
  demande: ForgePlanRequest | null;
  /** Heure du relevé poe.ninja des prix (secondes unix) ; null : valeurs indicatives. */
  releveA: number | null;
  busy: boolean;
  /** Actualise les prix depuis poe.ninja et relance le calcul. */
  onActualiser: () => void;
}) {
  const cout = useCout();
  const age = agePrixAnciens(releveA);
  const [vue, setVue] = useState<"arbre" | "etapes" | "courses">("arbre");
  const { plan } = result;
  const mc = plan.mc;
  const vues = [
    ["arbre", nt("Arbre de décision")],
    ["etapes", nt("Étapes")],
    ["courses", nt("Liste de courses")],
  ] as const;
  return (
    <div className="space-y-4">
      <div className="grid grid-cols-4 rounded-panel border border-ink-700 bg-ink-950">
        {result.depart ? (
          <Stat
            label={nt("Coût moyen")}
            value={cout(plan.expectedCost)}
            hint={t("depuis ton objet")}
          />
        ) : (
          <Stat
            label={nt("Coût moyen")}
            value={cout(plan.expectedCost + plan.baseCost)}
            hint={t("base neuve comprise ({montant})", {
              montant: cout(plan.baseCost),
            })}
          />
        )}
        <Stat
          label={nt("Une fois sur deux")}
          value={cout(mc?.medianCost)}
          hint={
            mc
              ? t("médiane de {n} crafts simulés", {
                  n: formatCount(mc.trials),
                })
              : undefined
          }
        />
        <Stat
          label={nt("Budget sûr (9 sur 10)")}
          value={cout(mc?.p90Cost)}
          hint={
            mc
              ? t("99 sur 100 : {montant}", { montant: cout(mc.p99Cost) })
              : undefined
          }
        />
        <Stat
          label={nt("Abandons")}
          value={mc ? formatCount(mc.meanAbandons) : "–"}
          hint={
            mc
              ? t("{n} étapes en moyenne", { n: formatCount(mc.meanSteps) })
              : undefined
          }
        />
      </div>
      {age && (
        <PrixAnciens
          age={age}
          busy={busy}
          onActualiser={onActualiser}
          apres={nt("Actualiser relance le calcul aux prix du jour.")}
        />
      )}
      {result.stock && <BilanStockVue bilan={result.stock} nom={(id, n) => (id === BASE_NEUVE ? t("Bases neuves") : n)} />}
      {mc && (
        <BudgetChance
          cle="augur.forge.budget"
          jeu="poe2"
          // Les quantiles sont hors base neuve : le budget saisi la comprend.
          chance={(b) =>
            chanceSousBudget(mc, result.depart ? b : b - plan.baseCost)
          }
          note={
            result.depart
              ? t(
                  "Budget depuis ton objet, d'après les crafts simulés et les prix de l'onglet Prix.",
                )
              : t(
                  "Budget base neuve comprise ({montant}), d'après les crafts simulés et les prix de l'onglet Prix.",
                  { montant: cout(plan.baseCost) },
                )
          }
        />
      )}

      {demande && (
        <BuyOrCraft
          key={JSON.stringify(demande)}
          result={result}
          demande={demande}
        />
      )}

      {result.poidsApproximatifs && (
        <StatePanel
          icon="alert"
          title={t("Coût très approximatif")}
          variant="warn"
        >
          {t(
            "Aucun poids mesuré pour cette classe d'objet : tous les mods ont le même poids dans le calcul.",
          )}
        </StatePanel>
      )}

      {(!result.complet || (result.poidsReportes ?? 0) > 0) && (
        <StatePanel icon="alert" title={t("Coût approximatif")} variant="warn">
          {!result.complet &&
            t(
              "{n} mod(s) de cette base n'ont pas de poids connu et sont écartés du calcul : le coût réel peut différer.",
              { n: result.sansPoids },
            )}
          {!result.complet && (result.poidsReportes ?? 0) > 0 && " "}
          {(result.poidsReportes ?? 0) > 0 &&
            t(
              "{n} mod(s) déplacés à la 1.0 reprennent leur poids d'avant la 1.0 (estimation).",
              { n: result.poidsReportes ?? 0 },
            )}
        </StatePanel>
      )}

      {(result.finitions?.length ?? 0) > 0 && (
        <StatePanel icon="info" title={t("Finitions")} variant="info">
          <ul className="flex flex-col gap-1">
            {result.finitions?.map((f) => (
              <li key={f.id}>
                <span className="font-medium text-text">{t(f.nom)}</span>
                {f.cout != null && (
                  <span className="font-mono">
                    {" "}
                    ({cout(f.cout)}, {f.compris ? t("compris dans le coût") : t("hors coût espéré")})
                  </span>
                )}
                {" : "}
                {f.texte}
              </li>
            ))}
          </ul>
        </StatePanel>
      )}

      {result.conseilFracture && (
        <StatePanel icon="info" title={t("Conseil : le mod à fracturer")} variant="info">
          {t(
            "Fracture plutôt « {conseille} » (niveau {niveauConseille}) que « {fracture} » (niveau {niveauFracture}) : l'Omen of Whittling retire toujours le mod du plus bas niveau, il ne touchera jamais au mod de niveau {niveauFracture}.",
            {
              conseille: result.conseilFracture.conseille,
              niveauConseille: result.conseilFracture.niveauConseille,
              fracture: result.conseilFracture.fracture,
              niveauFracture: result.conseilFracture.niveauFracture,
            },
          )}
        </StatePanel>
      )}

      {plan.flux && (
        <StatePanel icon="info" title={t("Dernière étape : un Flux")} variant="info">
          {t(
            "{etape}. Le plan crafte d'abord le mod sous l'autre élément ; le Flux ({montant}) est compris dans les coûts.",
            { etape: texteFlux(plan.flux), montant: cout(plan.flux.cost) },
          )}
        </StatePanel>
      )}

      <div className="flex gap-5 border-b border-ink-700 text-sm">
        {vues.map(([id, nom]) => (
          <button
            key={id}
            type="button"
            onClick={() => setVue(id)}
            className={`-mb-px border-b-2 pb-1.5 ${vue === id ? "border-accent font-semibold text-accent" : "border-transparent text-text-muted hover:text-text-primary"}`}
          >
            {t(nom)}
          </button>
        ))}
      </div>

      {vue === "arbre" && (
        <DecisionTree
          plan={plan}
          depuisObjet={result.depart != null}
          acheterBase={() => commands.openBaseTrade(plan.baseId, plan.ilvl)}
        />
      )}

      {vue === "etapes" && (
        <table className="w-full text-xs">
          <thead className="text-left text-text-subtle">
            <tr>
              <th className="py-1 font-normal">{t("Objet")}</th>
              <th className="font-normal">{t("Action")}</th>
              <th
                className="text-right font-normal"
                title={t("Coût espéré pour finir depuis cet état")}
              >
                {t("Reste")}
              </th>
            </tr>
          </thead>
          <tbody>
            {etapes(plan).map((n) => (
              <tr key={n.id} className="border-t border-ink-800 align-top">
                <td className="py-1 pr-2 text-text-muted">
                  {decrireEtat(n.state, nomsVoulus(plan.goal, n.state))}
                </td>
                <td className="py-1 pr-2 text-text-primary">
                  {n.action.isAbandon
                    ? t("Repartir d'une base neuve")
                    : t(n.action.label)}
                  {n.repeat && n.repeat.expectedAttempts > 1.05 && (
                    <span className="text-text-subtle">
                      {" "}
                      ·{" "}
                      {t("~{n} essais", {
                        n: formatCount(n.repeat.expectedAttempts),
                      })}
                    </span>
                  )}
                </td>
                <td className="whitespace-nowrap py-1 text-right font-mono text-text-muted">
                  {cout(n.costToGo)}
                </td>
              </tr>
            ))}
            {plan.flux && (
              <tr className="border-t border-ink-800 align-top">
                <td className="py-1 pr-2 text-text-muted">
                  {t("Objet du plan obtenu")}
                </td>
                <td className="py-1 pr-2 text-text-primary">
                  {texteFlux(plan.flux)}
                </td>
                <td className="whitespace-nowrap py-1 text-right font-mono text-text-muted">
                  {cout(plan.flux.cost)}
                </td>
              </tr>
            )}
          </tbody>
        </table>
      )}

      {vue === "courses" && (
        <table className="w-full max-w-xl text-xs">
          <thead className="text-left text-text-subtle">
            <tr>
              <th className="py-1 font-normal">
                {t("À acheter (en moyenne)")}
              </th>
              <th className="text-right font-normal">{t("Quantité")}</th>
              <th className="text-right font-normal">{t("Coût")}</th>
            </tr>
          </thead>
          <tbody>
            {plan.shopping.map((l) => (
              <tr key={l.id} className="border-t border-ink-800">
                <td className="py-1 pr-2 text-text-muted">{t(l.label)}</td>
                <td className="whitespace-nowrap py-1 pr-2 text-right font-mono text-text-subtle">
                  ×{formatCount(l.expectedCount)}
                </td>
                <td className="whitespace-nowrap py-1 text-right font-mono text-text-primary">
                  {cout(l.expectedCost)}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}

      <p className="text-[11px] text-text-subtle">
        {t("Calcul : {n} états, {ms} ms", {
          n: formatCount(plan.solver.states),
          ms: plan.solver.millis,
        })}
        {mc
          ? `, ${t("vérifié sur {n} crafts simulés (moyenne {montant})", { n: formatCount(mc.trials), montant: cout(mc.meanCost) })}`
          : ""}
        . {t("Corrige les prix dans l'onglet Prix.")}
      </p>
    </div>
  );
}

/** Demande envoyée à la Forge depuis une autre page ; un nouvel objet par clic. */
export type ForgeExternalRequest = { demande: ForgePlanRequest };

/**
 * Forge : choisir une base et un objectif, obtenir la stratégie au meilleur coût espéré (solveur
 * exact du cœur Rust) avec ses quantiles et ses achats.
 */
/** Repère du plan suivi (id et date de calcul) : change quand un plan est suivi ou recalculé. */
export function cleSuivi(h: ForgeHistory): string | null {
  const e = h.entrees.find((x) => x.id === h.suivi);
  return e ? `${e.id}:${e.calculeA}` : null;
}

export function ForgeCard({
  ligue,
  onReglages,
  demandeExterne = null,
}: {
  ligue: string | null;
  onReglages?: () => void;
  /** Demande venue d'ailleurs (Copilot, « Reforger dans la Forge ») : remplit le formulaire. */
  demandeExterne?: ForgeExternalRequest | null;
}) {
  const [bases, setBases] = useState<ForgeBase[]>([]);
  const [catalogue, setCatalogue] = useState<ForgeCatalogueEntry[]>([]);
  const [prices, setPrices] = useState<ForgePrices | null>(null);
  const [classe, setClasse] = useState("");
  const [baseId, setBaseId] = useState("");
  const [ilvl, setIlvl] = useState(82);
  const [affixes, setAffixes] = useState<ForgeAffixes | null>(null);
  const [voulus, setVoulus] = useState<ForgeWanted[]>([]);
  const [exclues, setExclues] = useState<string[]>([]);
  // Mode « Je n'ai que… » : seules les monnaies possédées servent (stock gardé en local).
  const [modeStock, setModeStockEtat] = useState(lireModeStock);
  const [stock, setStockEtat] = useState<Stock>(() => lireStock(CLE_STOCK));
  const setModeStock = (v: boolean) => {
    setResult(null);
    setModeStockEtat(v);
    try {
      localStorage.setItem(CLE_MODE_STOCK, v ? "1" : "0");
    } catch {
      // Stockage indisponible : le choix vaut pour cette session.
    }
  };
  const setStock = (s: Stock) => {
    setResult(null);
    setStockEtat(s);
    garderStock(CLE_STOCK, s);
  };
  const [depart, setDepart] = useState<Depart | null>(null);
  const [result, setResult] = useState<ForgePlanResult | null>(null);
  const [demandeCalculee, setDemandeCalculee] =
    useState<ForgePlanRequest | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [onglet, setOnglet] = useState<"plan" | "prix" | "historique">("plan");
  const [filtreMods, setFiltreMods] = useState("");
  const [rune, setRune] = useState("");
  const [finitions, setFinitions] = useState<ForgeFinitionOptions>({});
  const [chassesMin, setChassesMin] = useState("");
  const [familleMods, setFamilleMods] = useState<ForgeOrigine | "">("");
  const [erreurChargement, setErreurChargement] = useState<string | null>(null);
  // Forge en direct (idée n°14 du 29/12) : le plan se recalcule seul, en aperçu, à chaque changement.
  const [apercu, setApercu] = useState(false);
  const [enDirect, setEnDirect] = useState(false);
  const tourDirect = useRef(0);
  const notifier = useNotifier();
  const [suivi, setSuivi] = useState<ForgeTracking | null>(null);
  const [historique, setHistorique] = useState<ForgeHistory | null>(null);
  // Plan suivi choisi ailleurs (Copilot : « Suivre dans la Forge », répartition du budget…).
  const [suiviExterne, setSuiviExterne] = useState<ForgeExternalRequest | null>(null);
  // Plan suivi que la page connaît déjà (id et date de calcul), et calcul lancé ici en cours.
  // (undefined tant que l'historique n'est pas chargé : le plan restauré au démarrage ne remplit rien).
  const suiviConnu = useRef<string | null | undefined>(undefined);
  const calculLocal = useRef(false);
  const { majTaux } = useContext(AffichageContext);

  // Taux d'affichage Chaos / Divine : ceux de la table de prix (partagés avec l'overlay).
  useEffect(() => {
    if (prices) majTaux(prices.prix);
    // majTaux change à chaque rendu : seuls les prix déclenchent la mise à jour.
  }, [prices]);

  /** Chargement des bases, du catalogue, des prix et de l'historique ; une erreur se réessaie. */
  const charger = useCallback(() => {
    if (!isTauri()) return;
    setErreurChargement(null);
    const echec = (e: unknown) => setErreurChargement(message(e));
    void commands.getForgeBases().then(setBases).catch(echec);
    void commands.getForgeCatalogue().then(setCatalogue).catch(echec);
    void commands.getForgePrices().then(setPrices).catch(echec);
    void commands.getForgeTracking().then(setSuivi).catch(echec);
    void commands
      .getForgeHistory()
      .then((h) => {
        suiviConnu.current = cleSuivi(h);
        setHistorique(h);
      })
      .catch(echec);
  }, []);

  // La page reste montée quand on la quitte : un plan suivi depuis Copilot est relu ici, et le
  // formulaire montre ce plan (calculé en aperçu une fois les affixes chargés).
  useEffect(() => {
    if (!isTauri()) return;
    let fini = false;
    const arret = on.forgeTrackingChanged((jeu) => {
      if (jeu !== "poe2") return;
      void (async () => {
        try {
          const [s, h] = await Promise.all([commands.getForgeTracking(), commands.getForgeHistory()]);
          if (fini) return;
          setSuivi(s);
          setHistorique(h);
          const cle = cleSuivi(h);
          if (calculLocal.current || suiviConnu.current === undefined || cle === suiviConnu.current) {
            suiviConnu.current = cle;
            return;
          }
          suiviConnu.current = cle;
          const entree = h.entrees.find((e) => e.id === h.suivi);
          if (entree) setSuiviExterne({ demande: entree.demande });
        } catch {
          // Relu au prochain changement.
        }
      })();
    });
    return () => {
      fini = true;
      void arret.then((f) => f());
    };
  }, []);

  useEffect(() => {
    if (!isTauri()) return;
    charger();
    // Le plan suivi avant la fermeture est recalculé au démarrage : on relit le suivi un peu après.
    const timer = setTimeout(() => {
      void commands
        .getForgeTracking()
        .then(setSuivi)
        .catch(() => undefined);
    }, 4000);
    return () => clearTimeout(timer);
  }, [charger]);

  const classes = useMemo(() => basesParClasse(bases), [bases]);
  const basesDeClasse = classes.find(([c]) => c === classe)?.[1] ?? [];
  const baseChoisie = bases.find((b) => b.id === baseId);

  useEffect(() => {
    setAffixes(null);
    setResult(null);
    if (!baseId || !isTauri()) return;
    const timer = setTimeout(() => {
      commands
        .getForgeAffixes(baseId, ilvl, rune || null)
        .then((a) => {
          setAffixes(a);
          // On garde les voulus encore présents à ce niveau d'objet.
          setVoulus((v) =>
            v.filter((w) =>
              a.affixes.some((x) => cleAffixe(x) === cleAffixe(w)),
            ),
          );
        })
        .catch((e) => setError(message(e)));
    }, 250);
    return () => clearTimeout(timer);
  }, [baseId, ilvl, rune]);

  function toggle(a: ForgeAffix) {
    setResult(null);
    setVoulus((v) =>
      v.some((w) => cleAffixe(w) === cleAffixe(a))
        ? v.filter((w) => cleAffixe(w) !== cleAffixe(a))
        : [...v, { group: a.group, family: a.family, maxTier: TOUT_TIER }],
    );
  }

  function setNature(a: ForgeAffix, nature: ForgeNature | undefined) {
    setResult(null);
    setVoulus((v) => avecNature(v, a, nature));
  }

  function setTier(a: ForgeAffix, tier: number) {
    setResult(null);
    setVoulus((v) =>
      v.map((w) =>
        cleAffixe(w) === cleAffixe(a) ? { ...w, maxTier: tier } : w,
      ),
    );
  }

  // Demande en cours de saisie, quand elle est calculable (au moins un mod voulu, pas de conflit).
  const demandeDirecte: ForgePlanRequest | null =
    baseId && affixes && voulus.length > 0 && conflitsVoulus(affixes.affixes, voulus).length === 0
      ? {
          baseId,
          ilvl,
          voulus,
          exclues,
          objetDepart: depart?.texte ?? null,
          rune: rune || null,
          stock: stockDemande(modeStock, stock),
          finitions: finitionsDemande(finitions, affixes),
        }
      : null;
  const cleDirecte = demandeDirecte ? JSON.stringify(demandeDirecte) : null;

  useEffect(() => {
    if (!demandeDirecte || !isTauri()) return;
    const tour = ++tourDirect.current;
    const timer = setTimeout(() => {
      setEnDirect(true);
      commands
        .planForgeCraft(demandeDirecte, true)
        .then((r) => {
          if (tourDirect.current !== tour) return;
          setError(null);
          setResult(r);
          setDemandeCalculee(demandeDirecte);
          setApercu(true);
        })
        .catch((e: unknown) => {
          // Calcul remplacé par un plus récent : rien à dire.
          if (tourDirect.current !== tour || (isAppError(e) && e.code === "rateLimited")) return;
          setError(message(e));
        })
        .finally(() => {
          if (tourDirect.current === tour) setEnDirect(false);
        });
    }, 500);
    return () => clearTimeout(timer);
    // La clé résume la demande.
  }, [cleDirecte]);

  async function calculer(
    demande: ForgePlanRequest = {
      baseId,
      ilvl,
      voulus,
      exclues,
      objetDepart: depart?.texte ?? null,
      rune: rune || null,
      stock: stockDemande(modeStock, stock),
      finitions: finitionsDemande(finitions, affixes),
    },
  ) {
    // Un aperçu en route ne doit plus remplacer ce plan.
    tourDirect.current++;
    setEnDirect(false);
    setBusy(true);
    setError(null);
    setResult(null);
    calculLocal.current = true;
    try {
      setResult(await commands.planForgeCraft(demande));
      setApercu(false);
      setDemandeCalculee(demande);
      setSuivi(await commands.getForgeTracking());
      const h = await commands.getForgeHistory();
      suiviConnu.current = cleSuivi(h);
      setHistorique(h);
      notifier(t("Plan calculé : l'overlay le suit en jeu (Ctrl+Alt+C)."));
    } catch (err) {
      setError(message(err));
    } finally {
      calculLocal.current = false;
      setBusy(false);
    }
  }

  /** Prix anciens : nouveau relevé poe.ninja, puis même calcul aux nouveaux prix. */
  async function actualiserEtRecalculer() {
    setBusy(true);
    setError(null);
    try {
      setPrices(await commands.refreshForgePrices(ligue ?? DEFAULT_LEAGUE));
    } catch (err) {
      setError(message(err));
      setBusy(false);
      return;
    }
    setBusy(false);
    if (demandeCalculee) await calculer(demandeCalculee);
  }

  /** Remplit le formulaire avec une demande (base, objectif, objet de départ), sans calculer. */
  function remplir(demande: ForgePlanRequest) {
    const b = bases.find((x) => x.id === demande.baseId);
    if (b) setClasse(b.classe);
    setBaseId(demande.baseId);
    setIlvl(demande.ilvl);
    setRune(demande.rune ?? "");
    setFinitions(demande.finitions ?? {});
    setVoulus(demande.voulus);
    setExclues(demande.exclues);
    setModeStockEtat(demande.stock != null);
    if (demande.stock) setStockEtat(demande.stock);
    const texte = demande.objetDepart;
    setDepart(null);
    if (texte) {
      void commands
        .analyzeForgeItem(texte)
        .then((objet) => setDepart({ texte, objet }))
        .catch(() => undefined);
    }
    setOnglet("plan");
  }

  function rouvrir(e: ForgeHistoryEntry) {
    remplir(e.demande);
    void calculer(e.demande);
  }

  // « Reforger dans la Forge » (Copilot) : l'objet porté comme départ et ses autres mods à
  // garder ; le joueur ajoute le mod qu'il veut à la place. Une fois les bases chargées.
  const appliquee = useRef<ForgeExternalRequest | null>(null);
  useEffect(() => {
    if (!demandeExterne || appliquee.current === demandeExterne || bases.length === 0) return;
    appliquee.current = demandeExterne;
    setResult(null);
    setDemandeCalculee(null);
    remplir(demandeExterne.demande);
    // remplir ne dépend que des bases.
  }, [demandeExterne, bases]);

  // Plan suivi depuis Copilot : le formulaire le montre (aperçu calculé, déjà suivi par l'overlay).
  useEffect(() => {
    if (!suiviExterne || appliquee.current === suiviExterne || bases.length === 0) return;
    appliquee.current = suiviExterne;
    setResult(null);
    setDemandeCalculee(null);
    remplir(suiviExterne.demande);
    // remplir ne dépend que des bases.
  }, [suiviExterne, bases]);

  const suppression = useSuppressionDifferee<number>(async (id) => {
    try {
      setHistorique(await commands.deleteForgeHistoryEntry(id));
      setSuivi(await commands.getForgeTracking());
    } catch (err) {
      setError(message(err));
    }
  });

  function supprimer(e: ForgeHistoryEntry) {
    suppression.demander(e.id, t("Plan {nom} supprimé.", { nom: e.baseNom }));
  }

  if (!isTauri()) {
    return (
      <p className="text-sm text-text-subtle">
        {t("Forge fonctionne dans l'application.")}
      </p>
    );
  }

  const monnaies = [
    ...catalogue.filter(
      (c) =>
        c.genre === "monnaie" ||
        c.genre === "omen" ||
        c.genre === "os" ||
        c.genre === "marque" ||
        c.genre === "flux",
    ),
    {
      id: ESSENCES,
      nom: nt("Essences et Alloys (avec un prix)"),
      genre: "essence" as const,
    },
  ];
  return (
    <div className="space-y-4">
      <div className="flex gap-1 text-sm">
        {(["plan", "prix", "historique"] as const).map((o) => (
          <button
            key={o}
            type="button"
            onClick={() => setOnglet(o)}
            className={`rounded-chip px-3 py-1 ${onglet === o ? "bg-ink-800 text-text-primary" : "text-text-subtle hover:text-text-primary"}`}
          >
            {o === "plan"
              ? t("Plan de craft")
              : o === "prix"
                ? t("Prix")
                : t("Historique ({n})", { n: historique?.entrees.length ?? 0 })}
          </button>
        ))}
      </div>

      {erreurChargement && (
        <ErreurChargement
          message={t("Forge n'a pas pu charger ses données : {raison}", { raison: erreurChargement })}
          onRetry={charger}
        />
      )}

      {suivi && (
        <div className="flex flex-wrap items-center gap-2 rounded-chip border border-ink-700 bg-ink-950 px-3 py-2 text-xs">
          <span className="text-text-muted">
            {t("L'overlay suit le plan")}{" "}
            <span className="text-text-primary">{suivi.baseNom}</span>{" "}
            {t("(niv. {n} : {mods}).", {
              n: suivi.ilvl,
              mods: suivi.labels.map(libelleCourt).join(", "),
            })}{" "}
            {t(
              "En jeu, Ctrl+Alt+C sur l'objet en cours de craft affiche la prochaine étape.",
            )}
          </span>
          <button
            type="button"
            onClick={() =>
              void commands
                .stopForgeTracking()
                .then(() => setSuivi(null))
                .then(() => notifier(t("Suivi arrêté : l'overlay ne suit plus de plan.")))
                .then(() => commands.getForgeHistory().then(setHistorique))
                .catch((e) => setError(message(e)))
            }
            className="ml-auto rounded-chip border border-ink-600 px-2 py-0.5 text-text-primary hover:bg-ink-800"
          >
            {t("Arrêter le suivi")}
          </button>
        </div>
      )}

      {onglet === "historique" ? (
        <HistoryView
          historique={historique}
          busy={busy}
          onReopen={rouvrir}
          onDelete={supprimer}
          masques={suppression.masques}
        />
      ) : onglet === "prix" ? (
        <PriceTable
          prices={prices}
          catalogue={catalogue}
          ligue={ligue ?? DEFAULT_LEAGUE}
          onReglages={onReglages}
          onPrices={(p) => {
            setPrices(p);
            // Le plan affiché a été calculé avec les anciens prix.
            setResult(null);
          }}
        />
      ) : (
        <>
          <div className="flex flex-wrap items-end gap-2">
            <RechercheBase
              bases={bases}
              className={`${input} w-56`}
              onChoisir={(b) => {
                if (b.id === baseId) return;
                setClasse(b.classe);
                setBaseId(b.id);
                setRune("");
                setVoulus([]);
                setDepart(null);
              }}
            />
            <label className="flex flex-col gap-1 text-xs text-text-subtle">
              {t("Type d'objet")}
              <select
                value={classe}
                onChange={(e) => {
                  setClasse(e.target.value);
                  setBaseId("");
                  setVoulus([]);
                  setDepart(null);
                }}
                className={input}
              >
                <option value="">{t("Choisir…")}</option>
                {classes.map(([c]) => (
                  <option key={c} value={c}>
                    {nomClasse(c)}
                  </option>
                ))}
              </select>
            </label>
            <label className="flex flex-col gap-1 text-xs text-text-subtle">
              {t("Base")}
              <select
                value={baseId}
                disabled={!classe}
                onChange={(e) => {
                  setBaseId(e.target.value);
                  setRune("");
                  setVoulus([]);
                  setDepart(null);
                }}
                className={`${input} w-56`}
              >
                <option value="">{t("Choisir…")}</option>
                {basesDeClasse.map((b) => (
                  <option key={b.id} value={b.id}>
                    {b.nom} {t("(niv. {n})", { n: b.niveauDrop })}
                  </option>
                ))}
              </select>
            </label>
            <label className="flex flex-col gap-1 text-xs text-text-subtle">
              {t("Niveau d'objet")}
              <input
                type="number"
                min={1}
                max={100}
                value={ilvl}
                onChange={(e) => {
                  setIlvl(
                    Math.min(100, Math.max(1, Number(e.target.value) || 1)),
                  );
                  // L'objet de départ garde son niveau d'objet.
                  if (depart?.objet.ilvl != null) setDepart(null);
                }}
                className={`${input} w-20`}
              />
            </label>
            {(affixes?.runes?.length ?? 0) > 0 && (
              <label
                className="flex flex-col gap-1 text-xs text-text-subtle"
                title={t(
                  "Rune d'Expedition sertie dans l'objet : ses mods d'influence s'ajoutent à ceux de la base. Elle reste sur l'objet, chaque base neuve en demande une.",
                )}
              >
                {t("Rune d'influence")}
                <select
                  value={rune}
                  onChange={(e) => {
                    setRune(e.target.value);
                    setResult(null);
                  }}
                  className={`${input} w-60`}
                >
                  <option value="">{t("aucune")}</option>
                  {affixes?.runes?.map((r) => (
                    <option key={r.id} value={r.id}>
                      {r.nom} ({r.influence})
                    </option>
                  ))}
                </select>
              </label>
            )}
            {(affixes?.augment || affixes?.martiale) && (
              <fieldset className="flex flex-col gap-1 text-xs text-text-subtle">
                <legend className="mb-1">{t("Finitions")}</legend>
                <div className="flex flex-wrap items-center gap-3">
                  {affixes?.augment && (
                    <label
                      className="flex items-center gap-1"
                      title={t(
                        "Serle's Triumph serti dans la châsse d'Augment : un 4e suffixe permis. Son prix est compté une fois.",
                      )}
                    >
                      <input
                        type="checkbox"
                        checked={!!finitions.serle}
                        onChange={(e) => {
                          setFinitions({ ...finitions, serle: e.target.checked });
                          setResult(null);
                        }}
                      />
                      {t("Serle's Triumph (+1 suffixe)")}
                    </label>
                  )}
                  {affixes?.martiale && (
                    <label
                      className="flex items-center gap-1"
                      title={t(
                        "Whetstones jusqu'à 20 %, puis Vaal Blacksmith's Infuser jusqu'à 30 % (risque de corruption). Affiché à part, hors coût espéré.",
                      )}
                    >
                      <input
                        type="checkbox"
                        checked={!!finitions.qualite}
                        onChange={(e) => setFinitions({ ...finitions, qualite: e.target.checked })}
                      />
                      {t("Qualité jusqu'à 30 %")}
                    </label>
                  )}
                  {affixes?.augment && (
                    <label
                      className="flex items-center gap-1"
                      title={t(
                        "Vaal Orb en tout dernier pour une châsse de plus (l'objet est corrompu). Affiché à part, hors coût espéré.",
                      )}
                    >
                      <input
                        type="checkbox"
                        checked={!!finitions.chasseVaal}
                        onChange={(e) => setFinitions({ ...finitions, chasseVaal: e.target.checked })}
                      />
                      {t("Châsse en plus (Vaal Orb)")}
                    </label>
                  )}
                  {affixes?.augment && (
                    <label
                      className="flex items-center gap-1"
                      title={t(
                        "Nombre minimum de châsses de la base cherchée par « Acheter la base » (une base Exceptional en a une de plus). Vide : peu importe.",
                      )}
                    >
                      {t("Châsses min.")}
                      <input
                        value={chassesMin}
                        onChange={(e) => setChassesMin(e.target.value.replace(/\D/g, ""))}
                        inputMode="numeric"
                        className={`${input} w-12`}
                        aria-label={t("Châsses minimum de la base")}
                      />
                    </label>
                  )}
                </div>
              </fieldset>
            )}
            <button
              type="button"
              disabled={!baseId}
              onClick={() => {
                setError(null);
                void commands
                  .openBaseTrade(baseId, ilvl, chassesMin ? Number(chassesMin) : undefined)
                  .catch((e) => setError(message(e)));
              }}
              title={t("Ouvre le site de trade sur cette base neuve, niveau d'objet {n} ou plus (sans atteindre le niveau qui ajoute des mods au pool), dans la ligue des Réglages.", { n: ilvl })}
              className={`${btnSecondary} mb-px`}
            >
              {t("Acheter la base")}
            </button>
            <span className="pb-1 text-xs text-text-subtle">
              {t("{n} bases avec des poids connus", { n: bases.length })}
            </span>
          </div>

          <StartItemPicker
            depart={depart}
            onDepart={(d) => {
              setDepart(d);
              setResult(null);
              if (!d) return;
              // L'objet choisit la base et le niveau d'objet ; on garde les affixes voulus si la base ne change pas.
              setClasse(d.objet.classe);
              if (d.objet.baseId !== baseId) {
                setVoulus([]);
                setRune("");
              }
              setBaseId(d.objet.baseId);
              if (d.objet.ilvl !== null) setIlvl(d.objet.ilvl);
            }}
          />

          {baseId && !affixes && !error && <Skeleton lignes={6} />}
          {affixes && (
            <>
              <AffixFilter
                value={filtreMods}
                onChange={setFiltreMods}
                affixes={affixes.affixes}
                famille={familleMods}
                onFamille={setFamilleMods}
              />
              <div className="grid grid-cols-2 gap-4">
                <AffixColumn
                  slot="prefix"
                  affixes={affixes.affixes}
                  voulus={voulus}
                  onToggle={toggle}
                  onTier={setTier}
                  onNature={setNature}
                  parCote={baseChoisie?.maxParCote}
                  filtre={filtreMods}
                  famille={familleMods}
                />
                <AffixColumn
                  slot="suffix"
                  affixes={affixes.affixes}
                  voulus={voulus}
                  onToggle={toggle}
                  onTier={setTier}
                  onNature={setNature}
                  parCote={baseChoisie?.maxParCote}
                  filtre={filtreMods}
                  famille={familleMods}
                />
              </div>
              {baseChoisie?.approximatif && (
                <p className="text-xs text-signal-warn">
                  {t(
                    "Aucun poids mesuré pour cette classe d'objet : tous les mods ont le même poids, les probabilités et les coûts sont très approximatifs.",
                  )}
                </p>
              )}
              {affixes.sansPoids.length > 0 && (
                <p className="text-xs text-signal-warn">
                  {t(
                    "{n} mod(s) éligibles sans poids connu : ils sont écartés, les probabilités sont approximatives.",
                    { n: affixes.sansPoids.length },
                  )}
                </p>
              )}
              <details className="text-xs text-text-muted">
                <summary className="cursor-pointer text-text-subtle">
                  {t("Monnaies autorisées ({n}/{total})", {
                    n: monnaies.length - exclues.length,
                    total: monnaies.length,
                  })}
                </summary>
                <div className="mt-2 grid grid-cols-3 gap-x-4 gap-y-0.5">
                  {monnaies.map((m) => (
                    <label key={m.id} className="flex items-center gap-2">
                      <input
                        type="checkbox"
                        checked={!exclues.includes(m.id)}
                        onChange={() => {
                          setResult(null);
                          setExclues((x) =>
                            x.includes(m.id)
                              ? x.filter((i) => i !== m.id)
                              : [...x, m.id],
                          );
                        }}
                        className="accent-[var(--color-accent)]"
                      />
                      {t(m.nom)}
                    </label>
                  ))}
                </div>
              </details>
              <StockSaisie
                actif={modeStock}
                onActif={setModeStock}
                stock={stock}
                onStock={setStock}
                articles={catalogue
                  .filter((c) => c.genre !== "base" && c.genre !== "rune")
                  .map((c) => ({ id: c.id, nom: c.nom }))}
                courants={catalogue.filter((c) => c.genre === "monnaie").map((c) => c.id)}
                base={depart ? undefined : BASE_NEUVE}
                note={t(
                  "Indique ce que tu possèdes : la Forge n'utilise que ces monnaies (et les Omens, Essences… que tu as) et choisit la méthode qui a la meilleure chance de finir l'objet sans rien racheter. Les monnaies sans quantité sont écartées.",
                )}
              />
              <ConflitsVoulus affixes={affixes.affixes} voulus={voulus} />
              <div className="flex items-center gap-3">
                <button
                  type="button"
                  disabled={
                    busy ||
                    voulus.length === 0 ||
                    conflitsVoulus(affixes.affixes, voulus).length > 0
                  }
                  onClick={() => void calculer()}
                  className={btnPrimary}
                >
                  {busy
                    ? t("Calcul en cours…")
                    : result && apercu
                      ? t("Suivre ce plan en jeu")
                      : t("Calculer le plan")}
                </button>
                {enDirect && (
                  <span className="text-xs text-accent motion-safe:animate-pulse">{t("Calcul en direct…")}</span>
                )}
                {!enDirect && result && apercu && (
                  <span className="text-xs text-text-subtle">
                    {t("Aperçu à jour : le plan se recalcule à chaque changement.")}
                  </span>
                )}
                <span className="text-xs text-text-subtle">
                  {voulus.length === 0
                    ? t(
                        "Coche les affixes voulus (3 préfixes et 3 suffixes au plus).",
                      )
                    : depart
                      ? t("{n} affixe(s) voulu(s), depuis ton objet.", {
                          n: voulus.length,
                        })
                      : t("{n} affixe(s) voulu(s), depuis une base neuve.", {
                          n: voulus.length,
                        })}
                </span>
              </div>
            </>
          )}

          {error && (
            <StatePanel
              icon="alert"
              title={t("Calcul impossible")}
              variant="warn"
            >
              {t(error)}
            </StatePanel>
          )}
          {result && (
            <PlanView
              result={result}
              demande={demandeCalculee}
              releveA={prices?.marche?.releveA ?? null}
              busy={busy}
              onActualiser={() => void actualiserEtRecalculer()}
            />
          )}
        </>
      )}
    </div>
  );
}

/** Finitions demandées, limitées à celles que la base permet ; absentes s'il n'y en a aucune. */
function finitionsDemande(
  f: ForgeFinitionOptions,
  affixes: ForgeAffixes | null,
): ForgeFinitionOptions | undefined {
  const out: ForgeFinitionOptions = {
    ...(f.serle && affixes?.augment ? { serle: true } : {}),
    ...(f.qualite && affixes?.martiale ? { qualite: true } : {}),
    ...(f.chasseVaal && affixes?.augment ? { chasseVaal: true } : {}),
  };
  return Object.keys(out).length > 0 ? out : undefined;
}
