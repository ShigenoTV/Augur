import { StatePanel, locale, nt, t } from "@augur/ui";
import { useContext, useEffect, useMemo, useRef, useState } from "react";
import {
  commands,
  isAppError,
  isTauri,
  on,
  type ForgeAffix,
  type ForgePoe1Affixes,
  type ForgePoe1Base,
  type ForgePoe1Plan,
  type ForgePoe1Prices,
  type ForgePoe1Request,
  type ForgePoe1Result,
  type ForgePoe1StartItem,
  type ForgeNature,
  type ForgeOrigine,
  type ForgeSlot,
  type ForgeWanted,
} from "../bridge";
import { BudgetChance, PrixAnciens } from "./BudgetChance";
import { BilanStockVue, formatPart, garderStock, lireStock, StockSaisie, stockDemande, type Stock } from "./StockForge";
import { DecisionTree } from "./DecisionTree";
import { RechercheBase } from "./RechercheBase";
import {
  AffichagePoe1Context,
  useCoutPoe1,
} from "./devisePoe1";
import { AffixColumn, AffixFilter, ConflitsVoulus, StartItemPicker } from "./ForgeCard";
import { Chiffre } from "./retours";
import { AchatPoe1, HistoriquePoe1 } from "./ForgePoe1Suivi";
import {
  agePrixAnciens,
  avecNature,
  chanceQuantiles,
  cleAffixe,
  conflitsVoulus,
  etapes,
  formatCount,
  libelleCourt,
  lirePrix,
  nomClasse,
} from "./forge";
import {
  VOULUS_MAX_PLAN,
  arbrePoe1,
  type SituationPoe1,
  chiffrer,
  decisions,
  formatChance,
  formatChaos,
  formatEssais,
  libelleBase,
  prixEffectif,
  prixPourPlan,
  trouverEtape,
} from "./forgePoe1";

const btn =
  "rounded-chip px-3 py-1.5 text-sm font-semibold disabled:opacity-50";
const btnPrimary = `${btn} bg-accent text-accent-ink hover:bg-accent-strong`;
const btnSecondary = `${btn} border border-ink-600 text-text-primary hover:bg-ink-800`;
const input =
  "rounded-chip border border-ink-700 bg-ink-950 px-2 py-1 text-xs text-text-primary placeholder:text-text-subtle";
const TOUT_TIER = 255;
const CLE_PRIX = "augur.forgePoe1.prix";
const CLE_STOCK = "augur.forgePoe1.stock";
const CLE_MODE_STOCK = "augur.forgePoe1.modeStock";
/** Monnaies montrées d'office dans la saisie du stock « Je n'ai que… ». */
const MONNAIES_COURANTES = [
  "Orb of Transmutation",
  "Orb of Augmentation",
  "Orb of Alteration",
  "Regal Orb",
  "Orb of Alchemy",
  "Chaos Orb",
  "Exalted Orb",
  "Orb of Annulment",
  "Orb of Scouring",
  "Divine Orb",
  "Blessed Orb",
  "Veiled Chaos Orb",
  "Fracturing Orb",
  "Awakener's Orb",
  "Eldritch Chaos Orb",
  "Eldritch Exalted Orb",
  "Eldritch Annulment Orb",
  "Orb of Dominance",
];

function lireModeStock(): boolean {
  try {
    return localStorage.getItem(CLE_MODE_STOCK) === "1";
  } catch {
    return false;
  }
}

const message = (err: unknown) => (isAppError(err) ? err.message : String(err));

function lirePrixSaisis(): Record<string, number> {
  try {
    const v = JSON.parse(localStorage.getItem(CLE_PRIX) ?? "{}");
    return v && typeof v === "object" ? (v as Record<string, number>) : {};
  } catch {
    return {};
  }
}

function garderPrixSaisis(p: Record<string, number>) {
  try {
    localStorage.setItem(CLE_PRIX, JSON.stringify(p));
  } catch {
    // Stockage indisponible : les saisies durent jusqu'à la fermeture.
  }
}

/** Monnaies utilisées par le résultat, avec leur cote et la saisie du joueur (aucune source affichée). */
function PrixUtilises({
  noms,
  prix,
  saisis,
  onSaisie,
}: {
  noms: string[];
  prix: ForgePoe1Prices | null;
  saisis: Record<string, number>;
  onSaisie: (nom: string, v: number | null) => void;
}) {
  return (
    <details className="text-xs text-text-muted">
      <summary className="cursor-pointer text-text-subtle">
        {prix
          ? t("Prix utilisés (cote du marché, ligue {ligue})", {
              ligue: prix.league,
            })
          : t("Prix utilisés (cote en cours de chargement)")}
      </summary>
      {prix?.erreur && (
        <p className="mt-1 text-signal-warn">
          {t("Cote incomplète : {erreur}", { erreur: t(prix.erreur) })}
        </p>
      )}
      <table className="mt-2 w-full max-w-xl">
        <thead className="text-left text-text-subtle">
          <tr>
            <th className="font-normal">{t("Monnaie")}</th>
            <th className="font-normal">{t("Cote")}</th>
            <th className="font-normal">{t("Ton prix (Chaos)")}</th>
          </tr>
        </thead>
        <tbody>
          {noms.map((nom) => (
            <tr key={nom}>
              <td className="py-0.5 pr-3 text-text-primary">{nom}</td>
              <td className="pr-3 font-mono">
                {formatChaos(prix?.prix[nom] ?? null)}
              </td>
              <td>
                <input
                  defaultValue={saisis[nom] != null ? String(saisis[nom]) : ""}
                  placeholder={t("auto")}
                  onBlur={(e) => onSaisie(nom, lirePrix(e.target.value))}
                  className={`${input} w-24`}
                  aria-label={t("Prix de {nom}", { nom })}
                />
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </details>
  );
}

const SITUATIONS_MONTREES = 4;

const VUES = [
  ["arbre", nt("Arbre de décision")],
  ["etapes", nt("Étapes")],
  ["courses", nt("Liste de courses")],
] as const;

/** Pas à pas : quoi faire selon l'objet obtenu, en règles puis pour l'objet du joueur. */
function PasAPas({ plan, noms }: { plan: ForgePoe1Plan; noms: string[] }) {
  const cout = useCoutPoe1();
  const regles = useMemo(() => decisions(plan.etapes, noms), [plan, noms]);
  const metamods = useMemo(
    () =>
      [
        ...new Set(plan.etapes.flatMap((e) => (e.metamod ? [e.metamod] : []))),
      ].sort(),
    [plan],
  );
  const [situation, setSituation] = useState<SituationPoe1>({
    rarete: "Normal",
    voulus: noms.map(() => "absent"),
    autresPrefixes: 0,
    autresSuffixes: 0,
    metamod: null,
  });
  const etape = trouverEtape(plan.etapes, situation);
  const maj = (p: Partial<SituationPoe1>) =>
    setSituation((s) => ({ ...s, ...p }));
  const compte = (
    valeur: number,
    onChange: (n: number) => void,
    label: string,
  ) => (
    <label className="flex items-center gap-1">
      {t(label)}
      <select
        value={valeur}
        onChange={(e) => onChange(Number(e.target.value))}
        className={input}
        aria-label={t(label)}
      >
        {[0, 1, 2, 3].map((n) => (
          <option key={n} value={n}>
            {n}
          </option>
        ))}
      </select>
    </label>
  );
  return (
    <details className="text-xs text-text-muted">
      <summary className="cursor-pointer text-text-subtle">
        {t("Pas à pas : quoi faire selon l'objet obtenu")}
      </summary>
      <ul className="mt-2 space-y-1.5">
        {regles.map((r) => (
          <li key={`${r.rarete}-${r.action}`}>
            <span className="text-text-subtle">
              {t("Objet {rarete} : ", { rarete: t(r.rarete) })}
            </span>
            <span className="font-semibold text-text-primary">{r.action}</span>
            {r.parDefaut ? (
              <span> {t("dans les autres cas.")}</span>
            ) : r.rarete === "Normal" ? null : (
              <>
                <span> {t("si")} </span>
                {r.situations.slice(0, SITUATIONS_MONTREES).join(" ; ")}
                {r.situations.length > SITUATIONS_MONTREES &&
                  ` ; ${t("et {n} autre(s) cas", { n: r.situations.length - SITUATIONS_MONTREES })}`}
                .
              </>
            )}
          </li>
        ))}
      </ul>
      <div className="mt-3 space-y-2 rounded-card border border-ink-700 p-2">
        <p className="text-text-subtle">{t("Où en est ton objet ?")}</p>
        <div className="flex flex-wrap items-center gap-3">
          <label className="flex items-center gap-1">
            {t("Rareté")}
            <select
              value={situation.rarete}
              onChange={(e) =>
                maj({ rarete: e.target.value as SituationPoe1["rarete"] })
              }
              className={input}
              aria-label={t("Rareté")}
            >
              <option value="Normal">{t("Normal")}</option>
              <option value="Magique">{t("Magique")}</option>
              <option value="Rare">{t("Rare")}</option>
            </select>
          </label>
          {noms.map((nom, i) => (
            <label key={i} className="flex items-center gap-1">
              {nom}
              <select
                value={situation.voulus[i]}
                onChange={(e) =>
                  maj({
                    voulus: situation.voulus.map((v, j) =>
                      j === i
                        ? (e.target.value as SituationPoe1["voulus"][number])
                        : v,
                    ),
                  })
                }
                className={input}
                aria-label={nom}
              >
                <option value="absent">{t("absent")}</option>
                <option value="present">{t("présent")}</option>
                <option value="bas">{t("tier trop bas")}</option>
              </select>
            </label>
          ))}
          {compte(
            situation.autresPrefixes,
            (n) => maj({ autresPrefixes: n }),
            nt("Autres préfixes"),
          )}
          {compte(
            situation.autresSuffixes,
            (n) => maj({ autresSuffixes: n }),
            nt("Autres suffixes"),
          )}
          {metamods.length > 0 && (
            <label className="flex items-center gap-1">
              Metamod
              <select
                value={situation.metamod ?? ""}
                onChange={(e) => maj({ metamod: e.target.value || null })}
                className={input}
                aria-label="Metamod"
              >
                <option value="">{t("aucun")}</option>
                {metamods.map((m) => (
                  <option key={m} value={m}>
                    {m}
                  </option>
                ))}
              </select>
            </label>
          )}
        </div>
        {etape ? (
          <p className="text-sm">
            {t("À faire :")}{" "}
            <span className="font-semibold text-accent">{etape.action}</span>
            <span className="text-xs text-text-muted">
              {" "}
              {t("(reste environ {montant} en moyenne)", {
                montant: cout(etape.reste),
              })}
            </span>
          </p>
        ) : (
          <p className="text-text-subtle">
            {t(
              "Le plan ne passe presque jamais par cette situation : vérifie l'objet, ou repars d'un objet Normal.",
            )}
          </p>
        )}
      </div>
    </details>
  );
}

/** Chiffre clé du plan (même bande que la Forge PoE 2). */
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
    <div className="border-ink-700 px-3 py-2 [&:not(:last-child)]:border-r">
      <p className="text-xs text-text-subtle">{t(label)}</p>
      <p className="font-display text-lg font-semibold text-accent">
        <Chiffre value={value} sens="neutre" />
      </p>
      {hint && <p className="text-[11px] text-text-subtle">{hint}</p>}
    </div>
  );
}

/** Plan au coût moyen minimal, quand le solveur en a trouvé un. */
function PlanConseille({
  plan,
  noms,
  cotes,
  spam,
  prix,
  prixChanges,
  depuisObjet,
  base,
}: {
  plan: ForgePoe1Plan | null;
  /** Base et niveau d'objet du calcul, pour « Acheter la base » sur les cases « Nouvelle base ». */
  base: { baseId: string; ilvl: number } | null;
  /** Le plan repart de l'objet du joueur, pas d'un objet neuf. */
  depuisObjet: boolean;
  noms: string[];
  cotes: (ForgeSlot | undefined)[];
  spam: number | null;
  /** Prix utilisés par le calcul (Chaos), pour la liste de courses. */
  prix: Record<string, number>;
  prixChanges: boolean;
}) {
  const cout = useCoutPoe1();
  const [vue, setVue] = useState<"arbre" | "etapes" | "courses">("arbre");
  const arbre = useMemo(
    () => (plan ? arbrePoe1(plan, noms, prix, cotes) : null),
    [plan, noms, prix, cotes],
  );
  if (!plan) {
    return (
      <p className="text-[11px] text-text-subtle">
        {noms.length > VOULUS_MAX_PLAN
          ? t(
              "Plan conseillé (Exalted, Annulment, metamods) : jusqu'à {n} mods voulus pour l'instant.",
              { n: VOULUS_MAX_PLAN },
            )
          : t(
              "Pas de plan conseillé : des prix manquent, ou l'objet est hors d'atteinte.",
            )}
      </p>
    );
  }
  const sim = plan.simulation;
  // Les méthodes de spam partent d'une base neuve : pas de comparaison depuis l'objet du joueur.
  const gain =
    !depuisObjet && spam != null && plan.coutMoyen < spam * 0.98
      ? spam / plan.coutMoyen
      : null;
  return (
    <section className="space-y-2 rounded-card border border-accent/40 bg-ink-900 p-3">
      {plan.stock && <BilanStockVue bilan={plan.stock} />}
      <p className="text-sm text-text-muted">
        {depuisObjet
          ? t("Plan conseillé depuis ton objet : environ")
          : t("Plan conseillé : environ")}{" "}
        <span className="font-semibold text-accent">
          {cout(plan.coutMoyen)}
        </span>{" "}
        {t("en moyenne")}
        {gain != null && gain >= 1.05
          ? `, ${t("{n} fois moins que le meilleur spam", { n: gain.toLocaleString(locale(), { maximumFractionDigits: 1 }) })}`
          : ""}
        .
      </p>
      <p className="text-xs text-text-muted">
        {depuisObjet ? t("Sur ton objet, commence par :") : t("Commence par :")}{" "}
        <span className="text-text-primary">{plan.depart}</span>.{" "}
        {t(
          "Ensuite, à chaque étape, la meilleure action selon l'objet obtenu.",
        )}
      </p>
      <div className="grid grid-cols-3 rounded-panel border border-ink-700 bg-ink-950">
        <Stat
          label={nt("Coût moyen")}
          value={cout(plan.coutMoyen)}
          hint={depuisObjet ? t("depuis ton objet") : t("hors prix de la base")}
        />
        <Stat
          label={nt("Une fois sur deux")}
          value={cout(sim?.mediane)}
          hint={
            sim
              ? t("médiane de {n} crafts simulés", {
                  n: formatCount(sim.essais),
                })
              : undefined
          }
        />
        <Stat
          label={nt("Budget sûr (9 sur 10)")}
          value={cout(sim?.p90)}
          hint={
            sim
              ? t("99 sur 100 : {montant}", { montant: cout(sim.p99) })
              : undefined
          }
        />
      </div>
      {sim && (
        <BudgetChance
          cle="augur.forgePoe1.budget"
          jeu="poe1"
          chance={(b) =>
            chanceQuantiles(sim.quantiles, sim.essais, sim.interrompus, b)
          }
          note={
            depuisObjet
              ? t(
                  "Budget depuis ton objet, d'après les crafts simulés et les prix utilisés.",
                )
              : t(
                  "Budget hors prix de la base, d'après les crafts simulés et les prix utilisés.",
                )
          }
        />
      )}
      {arbre && plan.etapes.length > 0 && (
        <>
          <div className="flex gap-5 border-b border-ink-700 text-sm">
            {VUES.map(([id, nom]) => (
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
              plan={arbre.plan}
              formatCout={cout}
              decrire={arbre.decrire}
              depuisObjet={depuisObjet}
              acheterBase={base ? () => commands.openBaseTradePoe1(base.baseId, base.ilvl) : undefined}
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
                {etapes(arbre.plan).map((n) => (
                  <tr key={n.id} className="border-t border-ink-800 align-top">
                    <td className="py-1 pr-2 text-text-muted">
                      {arbre.decrire(n)}
                    </td>
                    <td className="py-1 pr-2 text-text-primary">
                      {n.action.label}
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
              </tbody>
            </table>
          )}
          {vue === "courses" && (
            <div className="space-y-3">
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
                  {arbre.plan.shopping.map((l) => (
                    <tr key={l.id} className="border-t border-ink-800">
                      <td className="py-1 pr-2 text-text-muted">{l.label}</td>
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
              <table className="text-xs">
                <thead className="text-left text-text-subtle">
                  <tr>
                    <th className="pr-4 font-normal">{t("Action")}</th>
                    <th className="font-normal">{t("Nombre moyen")}</th>
                  </tr>
                </thead>
                <tbody>
                  {plan.actions.map((a) => (
                    <tr key={a.action}>
                      <td className="py-0.5 pr-4 text-text-primary">
                        {a.action}
                      </td>
                      <td className="font-mono">{formatEssais(a.nombre)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </>
      )}
      {plan.etapes.length > 0 && <PasAPas plan={plan} noms={noms} />}
      {plan.sansPrix.length > 0 && (
        <p className="text-[11px] text-text-subtle">
          {t("Actions écartées faute de prix : {liste}.", {
            liste: plan.sansPrix.join(", "),
          })}
        </p>
      )}
      {prixChanges && (
        <p className="text-[11px] text-signal-warn">
          {t(
            "Un prix a changé depuis le calcul : relance « Comparer les méthodes ».",
          )}
        </p>
      )}
    </section>
  );
}

function Resultat({
  result,
  prix,
  saisis,
  onSaisie,
  nomsVoulus,
  cotesVoulus,
  prixChanges,
  busy,
  onActualiser,
  demande,
}: {
  result: ForgePoe1Result;
  /** Demande du calcul affiché (base et niveau d'objet). */
  demande: ForgePoe1Request | null;
  prix: ForgePoe1Prices | null;
  busy: boolean;
  /** Nouvelle cote poe.ninja, puis même calcul. */
  onActualiser: () => void;
  saisis: Record<string, number>;
  onSaisie: (nom: string, v: number | null) => void;
  /** Noms courts des mods voulus, dans l'ordre de la demande. */
  nomsVoulus: string[];
  /** Préfixe ou suffixe de chaque mod voulu (repère dans les cases du plan). */
  cotesVoulus: (ForgeSlot | undefined)[];
  prixChanges: boolean;
}) {
  const chiffrees = chiffrer(result.methodes, prix?.prix ?? {}, saisis);
  // Mode « Je n'ai que… » : la méthode la plus sûre avec le stock d'abord.
  const avecStock = chiffrees.some((m) => m.chanceStock);
  const lignes = avecStock
    ? [...chiffrees].sort((a, b) => (b.chanceStock?.chance ?? 0) - (a.chanceStock?.chance ?? 0))
    : chiffrees;
  const divine = prixEffectif("Divine Orb", prix?.prix ?? {}, saisis);
  const cout = useCoutPoe1();
  const { majDivine } = useContext(AffichagePoe1Context);
  // Cours de la Divine pour le choix « Coûts affichés en » de la barre latérale.
  useEffect(() => majDivine(divine), [divine]); // majDivine change à chaque rendu, sans effet sur le cours.
  const prixPlan = useMemo(
    () => prixPourPlan(prix?.prix ?? {}, saisis),
    [prix, saisis],
  );
  const noms = [
    ...new Set([
      ...result.methodes.flatMap((m) =>
        [...m.monnaies, ...(m.finition?.monnaies ?? [])].map((c) => c.nom),
      ),
      ...(result.plan?.monnaies.map((c) => c.nom) ?? []),
      ...(result.plan?.sansPrix ?? []),
    ]),
  ].sort();
  const meilleure = chiffrees[0];
  const age = agePrixAnciens(prix?.releveA);
  return (
    <div className="space-y-3">
      {age && (
        <PrixAnciens
          age={age}
          busy={busy}
          onActualiser={onActualiser}
          apres={nt("Actualiser relance le calcul à la cote du jour.")}
        />
      )}
      <PlanConseille
        plan={result.plan}
        noms={nomsVoulus}
        cotes={cotesVoulus}
        spam={meilleure?.coutMoyen ?? null}
        prix={prixPlan}
        depuisObjet={result.depart != null}
        prixChanges={prixChanges}
        base={demande}
      />
      {lignes.length === 0 ? (
        <StatePanel
          icon="flat"
          title={t("Aucune méthode de spam ne mène à cet objet")}
        >
          {t(
            "Essaie un tier plus bas, moins d'affixes, ou un niveau d'objet plus haut.",
          )}
        </StatePanel>
      ) : (
        <>
          {meilleure && meilleure.coutMoyen != null && (
            <p className="text-sm text-text-muted">
              {t("Méthode la moins chère :")}{" "}
              <span className="font-semibold text-text-primary">
                {meilleure.nom}
              </span>
              , {t("environ")}{" "}
              <span className="font-semibold text-accent">
                {cout(meilleure.coutMoyen)}
              </span>{" "}
              {t("en moyenne")} (
              {t("{n} essais", { n: formatEssais(meilleure.essaisMoyens) })}).
            </p>
          )}
          <table className="w-full text-xs">
            <thead className="text-left text-text-subtle">
              <tr className="border-b border-ink-700">
                <th className="py-1 font-normal">{t("Méthode")}</th>
                <th className="font-normal">{t("Chance par essai")}</th>
                <th className="font-normal">{t("Coût d'un essai")}</th>
                <th className="font-normal">{t("Coût moyen")}</th>
                <th
                  className="font-normal"
                  title={t(
                    "Essais pour réussir une fois sur deux, puis neuf fois sur dix",
                  )}
                >
                  {t("Essais (médian / 9 sur 10)")}
                </th>
                {avecStock && (
                  <th className="font-normal" title={t("Chance de réussir avec les essais que ton stock permet")}>
                    {t("Avec ton stock")}
                  </th>
                )}
              </tr>
            </thead>
            <tbody>
              {lignes.map((m) => (
                <tr key={m.id} className="border-b border-ink-800 align-top">
                  <td className="py-1.5 pr-3">
                    <p className="text-text-primary">{m.nom}</p>
                    <p className="text-[11px] text-text-subtle">{m.note}</p>
                    {m.finition && (
                      <p className="text-[11px] text-text-muted">
                        {t("Craft final : {monnaies}", {
                          monnaies: m.finition.monnaies
                            .map((c) => `${c.quantite} ${c.nom}`)
                            .join(" + "),
                        })}
                        {m.coutFinition != null
                          ? ` ${t("({montant}, payé une fois)", { montant: cout(m.coutFinition) })}`
                          : ""}
                      </p>
                    )}
                  </td>
                  <td className="pr-3 font-mono">{formatChance(m.chance)}</td>
                  <td className="pr-3 font-mono">
                    {m.coutEssai != null ? (
                      cout(m.coutEssai)
                    ) : (
                      <span className="text-signal-warn">
                        {t("prix inconnu")}
                      </span>
                    )}
                  </td>
                  <td className="pr-3 font-mono text-text-primary">
                    {cout(m.coutMoyen)}
                  </td>
                  <td className="font-mono">
                    {formatEssais(m.essaisP50)} / {formatEssais(m.essaisP90)}
                  </td>
                  {avecStock && (
                    <td className="pl-3 font-mono">
                      {m.chanceStock ? (
                        <>
                          <span className={m.chanceStock.chance >= 0.9 ? "text-signal-gain" : m.chanceStock.chance >= 0.5 ? "text-accent" : "text-signal-warn"}>
                            {formatPart(m.chanceStock.chance)}
                          </span>
                          <p className="text-[11px] text-text-subtle">
                            {m.chanceStock.essais === 0
                              ? t("il te manque : {nom}", { nom: m.chanceStock.limite ?? "–" })
                              : t("{n} essais ({nom} limite)", { n: formatEssais(m.chanceStock.essais), nom: m.chanceStock.limite ?? "–" })}
                          </p>
                        </>
                      ) : (
                        "–"
                      )}
                    </td>
                  )}
                </tr>
              ))}
            </tbody>
          </table>
        </>
      )}
      {result.ecartees.length > 0 && (
        <ul className="text-[11px] text-text-subtle">
          {result.ecartees.map((e) => (
            <li key={e.nom}>
              {e.nom} : {e.raison}.
            </li>
          ))}
        </ul>
      )}
      <PrixUtilises
        noms={noms}
        prix={prix}
        saisis={saisis}
        onSaisie={onSaisie}
      />
      <p className="text-[11px] text-text-subtle">
        {t(
          "Coûts hors prix de la base. Le coût moyen suppose qu'on recommence jusqu'à réussir, plus le craft d'établi final s'il y en a un ; un essai sur deux finit avant le nombre médian. Les crafts d'établi doivent être débloqués.",
        )}
      </p>
    </div>
  );
}

/** Double influence : « Hunter+Shaper » (une seule influence : « Shaper »). */
function separerInfluences(
  influence: string | null,
): [string | null, string | null] {
  const [a, b] = (influence ?? "").split("+").filter((x) => x.length > 0);
  return [a ?? null, b ?? null];
}

function joindreInfluences(a: string | null, b: string | null): string | null {
  const v = [a, b].filter((x): x is string => x != null);
  return v.length > 0 ? v.join("+") : null;
}

/** Forge en mode PoE 1 : méthodes de spam classées par coût moyen. */
export function ForgePoe1Card() {
  const [bases, setBases] = useState<ForgePoe1Base[]>([]);
  const [classe, setClasse] = useState("");
  const [baseId, setBaseId] = useState("");
  const [ilvl, setIlvl] = useState(84);
  const [influence, setInfluence] = useState<string | null>(null);
  const [eldritch, setEldritch] = useState<"exarch" | "eater" | null>(null);
  /** Base sans influence : l'influence choisie se pose par son Exalted Orb (Shaper's, Elder's…). */
  const [sansInfluence, setSansInfluence] = useState(false);
  /** Memory Strands de l'objet au départ (0 à 100). */
  const [brins, setBrins] = useState(0);
  const [influence1, influence2] = separerInfluences(influence);
  const [affixes, setAffixes] = useState<ForgePoe1Affixes | null>(null);
  const [voulus, setVoulus] = useState<ForgeWanted[]>([]);
  const [filtreMods, setFiltreMods] = useState("");
  const [familleMods, setFamilleMods] = useState<ForgeOrigine | "">("");
  const [result, setResult] = useState<ForgePoe1Result | null>(null);
  // Demande du dernier calcul (« crafter ou acheter ») et compteur pour relire l'historique.
  const [demandeCalcul, setDemandeCalcul] = useState<ForgePoe1Request | null>(
    null,
  );
  const [versionHistorique, setVersionHistorique] = useState(0);
  const [prix, setPrix] = useState<ForgePoe1Prices | null>(null);
  const [saisis, setSaisis] = useState<Record<string, number>>(lirePrixSaisis);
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
  const setStock = (st: Stock) => {
    setResult(null);
    setStockEtat(st);
    garderStock(CLE_STOCK, st);
  };
  // La saisie du stock propose toutes les monnaies cotées : la cote est lue dès que le mode est choisi.
  useEffect(() => {
    if (!modeStock || prix || !isTauri()) return;
    void commands
      .getForgePoe1Prices()
      .then(setPrix)
      .catch(() => undefined);
  }, [modeStock]);
  const [busy, setBusy] = useState(false);
  // Forge en direct (idée n°14 du 29/12) : méthodes recalculées seules, en aperçu.
  const [apercu, setApercu] = useState(false);
  const [enDirect, setEnDirect] = useState(false);
  const tourDirect = useRef(0);
  const [error, setError] = useState<string | null>(null);
  /** Prix envoyés au dernier calcul, pour signaler un plan devenu périmé. */
  const [prixCalcul, setPrixCalcul] = useState("");
  /** Objet en possession d'où le plan conseillé repart (null : objet neuf). */
  const [depart, setDepart] = useState<{
    texte: string;
    objet: ForgePoe1StartItem;
  } | null>(null);
  /** Clé du composant de l'objet de départ : change pour vider la zone de texte au reset. */
  const [cleDepart, setCleDepart] = useState(0);

  /** Remet le plan à zéro : affixes voulus, objet de départ et résultat (la base reste choisie). */
  function reinitialiser() {
    setVoulus([]);
    setResult(null);
    setDepart(null);
    setCleDepart((k) => k + 1);
    setError(null);
  }

  useEffect(() => {
    if (!isTauri()) return;
    void commands
      .getForgePoe1Bases()
      .then(setBases)
      .catch((e) => setError(message(e)));
  }, []);

  const classes = useMemo(
    () =>
      [...new Set(bases.map((b) => b.classe))].sort((a, b) =>
        a.localeCompare(b),
      ),
    [bases],
  );
  const basesDeClasse = bases.filter((b) => b.classe === classe);
  const base = bases.find((b) => b.id === baseId) ?? null;

  useEffect(() => {
    setAffixes(null);
    setResult(null);
    if (!baseId || !isTauri()) return;
    const timer = setTimeout(() => {
      commands
        .getForgePoe1Affixes(baseId, ilvl, influence)
        .then((a) => {
          setAffixes(a);
          setVoulus((v) =>
            v.filter((w) =>
              a.affixes.some((x) => cleAffixe(x) === cleAffixe(w)),
            ),
          );
        })
        .catch((e) => setError(message(e)));
    }, 250);
    return () => clearTimeout(timer);
  }, [baseId, ilvl, influence]);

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

  const cleDirecte =
    baseId && affixes && voulus.length > 0 && conflitsVoulus(affixes.affixes, voulus).length === 0
      ? JSON.stringify([baseId, ilvl, influence, voulus, saisis, depart?.texte ?? null, eldritch, sansInfluence, brins, stockDemande(modeStock, stock)])
      : null;

  useEffect(() => {
    if (!cleDirecte || !isTauri()) return;
    const tour = ++tourDirect.current;
    const timer = setTimeout(() => {
      setEnDirect(true);
      void (async () => {
        try {
          const cote = prix ?? (await commands.getForgePoe1Prices().catch(() => null));
          if (tourDirect.current !== tour) return;
          if (cote !== prix) setPrix(cote);
          const envoyes = prixPourPlan(cote?.prix ?? {}, saisis);
          const demande: ForgePoe1Request = {
            baseId,
            ilvl,
            influence,
            voulus,
            prix: envoyes,
            objetDepart: depart?.texte ?? null,
            eldritch: influence ? null : eldritch,
            sansInfluence: influence1 != null && influence2 == null && sansInfluence,
            brins,
            stock: stockDemande(modeStock, stock),
          };
          const r = await commands.planForgePoe1(demande, true);
          if (tourDirect.current !== tour) return;
          setError(null);
          setResult(r);
          setDemandeCalcul(demande);
          setPrixCalcul(JSON.stringify(envoyes));
          setApercu(true);
        } catch (err) {
          if (tourDirect.current === tour) setError(message(err));
        } finally {
          if (tourDirect.current === tour) setEnDirect(false);
        }
      })();
    }, 500);
    return () => clearTimeout(timer);
    // La clé résume la demande.
  }, [cleDirecte]);

  async function calculer(coteFraiche: ForgePoe1Prices | null = null) {
    tourDirect.current++;
    setEnDirect(false);
    setBusy(true);
    setError(null);
    setResult(null);
    try {
      const cote =
        coteFraiche ??
        prix ??
        (await commands.getForgePoe1Prices().catch(() => null));
      if (cote !== prix) setPrix(cote);
      const envoyes = prixPourPlan(cote?.prix ?? {}, saisis);
      const demande: ForgePoe1Request = {
        baseId,
        ilvl,
        influence,
        voulus,
        prix: envoyes,
        objetDepart: depart?.texte ?? null,
        eldritch: influence ? null : eldritch,
        sansInfluence:
          influence1 != null && influence2 == null && sansInfluence,
        brins,
        stock: stockDemande(modeStock, stock),
      };
      setResult(await commands.planForgePoe1(demande));
      setApercu(false);
      setDemandeCalcul(demande);
      setVersionHistorique((v) => v + 1);
      setPrixCalcul(JSON.stringify(envoyes));
    } catch (err) {
      setError(message(err));
    } finally {
      setBusy(false);
    }
  }

  /** Cote ancienne : nouveau relevé poe.ninja, puis même calcul (base, affixes et objet inchangés). */
  async function actualiserEtRecalculer() {
    let cote: ForgePoe1Prices;
    try {
      cote = await commands.getForgePoe1Prices();
    } catch (err) {
      setError(message(err));
      return;
    }
    await calculer(cote);
  }

  // La page reste montée quand on la quitte : un plan suivi depuis Copilot (« Suivre dans la
  // Forge », répartition du budget…) est relu ici, et le formulaire montre ce plan.
  const racine = useRef<HTMLDivElement>(null);
  const suiviConnu = useRef<string | null | undefined>(undefined);
  const [suiviExterne, setSuiviExterne] = useState<ForgePoe1Request | null>(null);
  useEffect(() => {
    if (!isTauri()) return;
    let fini = false;
    const relire = async (remplirSiAilleurs: boolean) => {
      const h = await commands.getForgePoe1History();
      if (fini) return;
      const e = h.entrees.find((x) => x.id === h.suivi);
      const cle = e ? `${e.id}:${e.at}` : null;
      // Page cachée (offsetParent nul) : le plan a été suivi depuis une autre page.
      const ailleurs = racine.current?.offsetParent === null;
      if (remplirSiAilleurs && ailleurs && e && suiviConnu.current !== undefined && cle !== suiviConnu.current) {
        setSuiviExterne(e.demande);
      }
      suiviConnu.current = cle;
    };
    void relire(false).catch(() => undefined);
    const arret = on.forgeTrackingChanged((jeu) => {
      if (jeu !== "poe1") return;
      setVersionHistorique((v) => v + 1);
      void relire(true).catch(() => undefined);
    });
    return () => {
      fini = true;
      void arret.then((f) => f());
    };
  }, []);

  useEffect(() => {
    if (!suiviExterne || bases.length === 0) return;
    rouvrir(suiviExterne);
    setSuiviExterne(null);
    // rouvrir ne dépend que des bases.
  }, [suiviExterne, bases]);

  /** Remet dans le panneau un plan de l'historique (base, niveau, influence, affixes voulus). */
  function rouvrir(d: ForgePoe1Request) {
    const b = bases.find((x) => x.id === d.baseId);
    if (!b)
      return setError(
        t("Cette base n'est plus dans les données de la Forge PoE 1."),
      );
    setClasse(b.classe);
    setBaseId(d.baseId);
    setIlvl(d.ilvl);
    setInfluence(d.influence);
    setEldritch(d.eldritch ?? null);
    setSansInfluence(d.sansInfluence ?? false);
    setBrins(d.brins ?? 0);
    setModeStockEtat(d.stock != null);
    if (d.stock) setStockEtat(d.stock);
    setVoulus(d.voulus);
    setDepart(null);
    setCleDepart((k) => k + 1);
    setResult(null);
    setError(null);
  }

  function saisir(nom: string, v: number | null) {
    setSaisis((s) => {
      const n = { ...s };
      if (v == null) delete n[nom];
      else n[nom] = v;
      garderPrixSaisis(n);
      return n;
    });
  }

  const nomsVoulus = voulus.map((w, i) => {
    const a = affixes?.affixes.find((x) => cleAffixe(x) === cleAffixe(w));
    return a ? libelleCourt(a.libelle) : t("mod {n}", { n: i + 1 });
  });
  const cotesVoulus = voulus.map((w) => affixes?.affixes.find((x) => cleAffixe(x) === cleAffixe(w))?.slot);

  if (!isTauri()) {
    return (
      <p className="text-sm text-text-subtle">
        {t("Forge fonctionne dans l'application.")}
      </p>
    );
  }

  return (
    <div ref={racine} className="space-y-4">
      <div className="flex flex-wrap items-end gap-2">
        <RechercheBase
          bases={bases}
          className={`${input} w-56`}
          libelle={(b) => libelleBase(b, bases)}
          onChoisir={(b) => {
            if (b.id === baseId) return;
            if (b.classe !== classe) setInfluence(null);
            setClasse(b.classe);
            setBaseId(b.id);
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
              setInfluence(null);
              setVoulus([]);
              setDepart(null);
            }}
            className={input}
          >
            <option value="">{t("Choisir…")}</option>
            {classes.map((c) => (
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
              setVoulus([]);
              setDepart(null);
            }}
            className={`${input} w-72`}
          >
            <option value="">{t("Choisir…")}</option>
            {basesDeClasse.map((b) => (
              <option key={b.id} value={b.id}>
                {libelleBase(b, basesDeClasse)}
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
              setIlvl(Math.min(100, Math.max(1, Number(e.target.value) || 1)));
              // L'objet de départ garde son niveau d'objet.
              if (depart?.objet.ilvl != null) setDepart(null);
            }}
            className={`${input} w-20`}
          />
        </label>
          <button
            type="button"
            disabled={!baseId}
            onClick={() => {
              setError(null);
              void commands.openBaseTradePoe1(baseId, ilvl).catch((e) => setError(message(e)));
            }}
            title={t("Ouvre le site de trade sur cette base neuve, niveau d'objet {n} ou plus, dans la ligue des Réglages.", { n: ilvl })}
            className={`${btnSecondary} mb-px`}
          >
            {t("Acheter la base")}
          </button>
        <label className="flex flex-col gap-1 text-xs text-text-subtle">
          {t("Influence")}
          <select
            value={influence1 ?? ""}
            disabled={!base || base.influences.length === 0}
            onChange={(e) => {
              const v = e.target.value || null;
              setInfluence(
                joindreInfluences(v, v === influence2 ? null : influence2),
              );
              setResult(null);
            }}
            className={input}
          >
            <option value="">{t("Aucune")}</option>
            {base?.influences.map((i) => (
              <option key={i} value={i}>
                {i}
              </option>
            ))}
          </select>
        </label>
        <label
          className="flex flex-col gap-1 text-xs text-text-subtle"
          title={t(
            "Objet à double influence (par exemple après un Awakener's Orb) : les mods des deux influences peuvent sortir.",
          )}
        >
          {t("Seconde influence")}
          <select
            value={influence2 ?? ""}
            disabled={!base || influence1 == null}
            onChange={(e) => {
              setInfluence(
                joindreInfluences(influence1, e.target.value || null),
              );
              setResult(null);
            }}
            className={input}
          >
            <option value="">{t("Aucune")}</option>
            {base?.influences
              .filter((i) => i !== influence1)
              .map((i) => (
                <option key={i} value={i}>
                  {i}
                </option>
              ))}
          </select>
        </label>
        <label
          className="flex flex-col gap-1 text-xs text-text-subtle"
          title={t(
            "Implicites Eldritch déjà posés sur l'objet : les monnaies Eldritch ne touchent que les préfixes (Exarch dominant) ou les suffixes (Eater dominant). Pas d'implicites Eldritch sur un objet influencé.",
          )}
        >
          {t("Implicites Eldritch")}
          <select
            value={influence ? "" : (eldritch ?? "")}
            disabled={!base || influence != null}
            onChange={(e) => {
              setEldritch(
                (e.target.value || null) as "exarch" | "eater" | null,
              );
              setResult(null);
            }}
            className={input}
          >
            <option value="">{t("Aucun")}</option>
            <option value="exarch">{t("Exarch dominant (préfixes)")}</option>
            <option value="eater">{t("Eater dominant (suffixes)")}</option>
          </select>
        </label>
        <label
          className="flex flex-col gap-1 text-xs text-text-subtle"
          title={t(
            "Memory Strands de la base : les monnaies qui relancent des mods ne tirent que les meilleurs tiers, et en consomment au passage. Un objet de départ qui en affiche les remplace. Calcul plus long avec des Strands.",
          )}
        >
          {t("Memory Strands")}
          <input
            type="number"
            min={0}
            max={100}
            value={brins}
            disabled={!base}
            onChange={(e) => {
              const n = Math.round(Number(e.target.value));
              setBrins(Number.isFinite(n) ? Math.min(100, Math.max(0, n)) : 0);
              setResult(null);
            }}
            className={input}
          />
        </label>
      </div>

      {influence1 != null && influence2 == null && (
        <label
          className="flex items-center gap-2 text-xs text-text-subtle"
          title={t(
            "Le plan part d'une base sans influence : les mods {inf} ne sortent qu'après le {orbe}, qui pose l'influence et un mod {inf} sur un objet Rare.",
            { inf: influence1, orbe: `${influence1}'s Exalted Orb` },
          )}
        >
          <input
            type="checkbox"
            checked={sansInfluence}
            onChange={(e) => {
              setSansInfluence(e.target.checked);
              setResult(null);
            }}
          />
          {t("Base sans influence (influence posée par le {orbe})", {
            orbe: `${influence1}'s Exalted Orb`,
          })}
        </label>
      )}

      {base && base.implicites.length > 0 && (
        <p className="text-xs text-text-subtle">
          {t("Implicite : {liste}", { liste: base.implicites.join(" · ") })}
        </p>
      )}

      <StartItemPicker<ForgePoe1StartItem>
        key={cleDepart}
        depart={depart}
        analyser={(texte) => commands.analyzeForgePoe1Item(texte)}
        onDepart={(d) => {
          setDepart(d);
          setResult(null);
          if (!d) return;
          // L'objet choisit la base, le niveau d'objet et l'influence ; on garde les affixes voulus si la base ne change pas.
          setClasse(d.objet.classe);
          if (d.objet.baseId !== baseId) setVoulus([]);
          setBaseId(d.objet.baseId);
          if (d.objet.ilvl !== null) setIlvl(d.objet.ilvl);
          setInfluence(d.objet.influence);
        }}
      />
      {depart?.objet.metamod && (
        <p className="text-xs text-text-subtle">
          {t("Metamod d'établi sur l'objet : {nom}.", {
            nom: depart.objet.metamod,
          })}
        </p>
      )}
      {depart?.objet.mods.some((m) => m.fracture) && (
        <p className="text-xs text-text-subtle">
          {t(
            "Objet fracturé : le mod fracturé reste quoi qu'on fasse, le plan ne le retire jamais.",
          )}
        </p>
      )}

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
              essenceHint={nt(
                "Posé seulement par une Essence, un fossile ou un dévoilement (monnaie voilée)",
              )}
              parCote={base?.maxParCote}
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
              essenceHint={nt(
                "Posé seulement par une Essence, un fossile ou un dévoilement (monnaie voilée)",
              )}
              parCote={base?.maxParCote}
              filtre={filtreMods}
                  famille={familleMods}
            />
          </div>
          <StockSaisie
            actif={modeStock}
            onActif={setModeStock}
            stock={stock}
            onStock={setStock}
            articles={[...new Set([...MONNAIES_COURANTES, ...Object.keys(prix?.prix ?? {}), ...Object.keys(saisis)])]
              .sort((a, b) => a.localeCompare(b))
              .map((nom) => ({ id: nom, nom }))}
            courants={MONNAIES_COURANTES}
            note={t(
              "Indique ce que tu possèdes : la Forge n'utilise que ces monnaies et choisit le plan qui a la meilleure chance de finir l'objet sans rien racheter ; chaque méthode de spam dit sa chance avec les essais que ton stock permet. Les bases neuves ne sont pas comptées.",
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
                  ? t("Garder ce plan dans l'historique")
                  : t("Comparer les méthodes")}
            </button>
            {enDirect && <span className="text-xs text-accent motion-safe:animate-pulse">{t("Calcul en direct…")}</span>}
            <button
              type="button"
              disabled={busy || (voulus.length === 0 && !result && !depart)}
              onClick={reinitialiser}
              className={btnSecondary}
              title={t(
                "Décoche les affixes voulus, retire l'objet de départ et efface le résultat",
              )}
            >
              {t("Réinitialiser")}
            </button>
            {result && (
              <button
                type="button"
                disabled={busy}
                onClick={() =>
                  void commands
                    .getForgePoe1Prices()
                    .then(setPrix)
                    .catch((e) => setError(message(e)))
                }
                className={btnSecondary}
              >
                {t("Actualiser la cote")}
              </button>
            )}
            <span className="text-xs text-text-subtle">
              {voulus.length === 0
                ? t(
                    "Coche les affixes voulus (3 préfixes et 3 suffixes au plus).",
                  )
                : t("{n} affixe(s) voulu(s) : {liste}.", {
                    n: voulus.length,
                    liste: voulus
                      .map((w) =>
                        affixes.affixes.find(
                          (a) => cleAffixe(a) === cleAffixe(w),
                        ),
                      )
                      .filter((a): a is ForgeAffix => Boolean(a))
                      .map((a) => libelleCourt(a.libelle))
                      .join(", "),
                  })}
            </span>
          </div>
        </>
      )}

      {error && (
        <StatePanel icon="alert" title={t("Calcul impossible")} variant="warn">
          {t(error)}
        </StatePanel>
      )}
      {result && (
        <Resultat
          result={result}
          prix={prix}
          saisis={saisis}
          onSaisie={saisir}
          nomsVoulus={nomsVoulus}
          cotesVoulus={cotesVoulus}
          prixChanges={
            prixCalcul !== "" &&
            prixCalcul !==
              JSON.stringify(prixPourPlan(prix?.prix ?? {}, saisis))
          }
          busy={busy}
          demande={demandeCalcul}
          onActualiser={() => void actualiserEtRecalculer()}
        />
      )}
      {result?.plan && demandeCalcul && (
        <AchatPoe1 demande={demandeCalcul} coutCraft={result.plan.coutMoyen} />
      )}

      <div className="space-y-2 border-t border-ink-700 pt-3">
        <p className="text-sm font-semibold text-text-primary">
          {t("Historique et suivi en jeu")}
        </p>
        <HistoriquePoe1 version={versionHistorique} onRouvrir={rouvrir} />
      </div>
    </div>
  );
}
