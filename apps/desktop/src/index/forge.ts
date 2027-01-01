import { locale, nt, t, tn } from "@augur/ui";
/** Forge : mise en forme des données du cœur Rust pour le panneau (fonctions pures, testées). */
import type {
  ForgeActionNode,
  ForgeAffix,
  ForgeBase,
  ForgeFluxStep,
  ForgeItemSummary,
  ForgeNature,
  ForgeOrigine,
  ForgePlan,
  ForgeSlot,
  ForgeTerminalNode,
  ForgeVerify,
  ForgeWanted,
} from "../bridge";
import { DEVISES, formatCout, type Affichage } from "./devise";

/** Places d'un Rare ordinaire (le plafond propre à la base n'est pas encore extrait). */
export const MAX_PAR_COTE = 3;
export const MAX_VOULUS = 6;

const nombre = (v: number, dec: number) =>
  v.toLocaleString(locale(), {
    minimumFractionDigits: dec,
    maximumFractionDigits: dec,
  });

/** Prix ou coût en Exalted Orbs, arrondi selon l'ordre de grandeur. */
export const formatEx = (v: number | null | undefined): string => formatCout(v);

export function formatPercent(p: number): string {
  if (!Number.isFinite(p)) return "–";
  if (p > 0 && p < 0.001) return `< ${nombre(0.1, 1)} %`;
  return `${nombre(p * 100, 1)} %`;
}

export function formatCount(v: number): string {
  return v >= 10 ? nombre(v, 0) : nombre(v, 1);
}

export const SLOT_LABEL: Record<ForgeSlot, string> = {
  prefix: nt("Préfixes"),
  suffix: nt("Suffixes"),
};

/** Bases regroupées par classe, classes dans l'ordre alphabétique. */
/** Nom affiché d'une classe d'objet (les classes des tables du jeu sans espace). */
export function nomClasse(classe: string): string {
  const noms: Record<string, string> = {
    LifeFlask: "Life Flask",
    ManaFlask: "Mana Flask",
    UtilityFlask: "Charm",
    TrapTool: "Trap",
    TowerShield: "Tower Shield",
    CrestShield: "Crest Shield",
    HybridFlask: "Hybrid Flask",
    AbyssJewel: "Abyss Jewel",
  };
  return noms[classe] ?? classe;
}

export function basesParClasse(bases: ForgeBase[]): [string, ForgeBase[]][] {
  const m = new Map<string, ForgeBase[]>();
  for (const b of bases) m.set(b.classe, [...(m.get(b.classe) ?? []), b]);
  return [...m.entries()].sort(([a], [b]) => a.localeCompare(b));
}

export const cleAffixe = (a: { group: number; family: number }) =>
  `${a.group}:${a.family}`;

/**
 * Peut-on encore viser cet affixe ? Faux si l'objectif est plein (6 voulus) ou si ce côté
 * (préfixe / suffixe) a déjà 3 voulus.
 */
export function peutAjouter(
  affixes: ForgeAffix[],
  voulus: ForgeWanted[],
  a: ForgeAffix,
  parCote = MAX_PAR_COTE,
): boolean {
  if (voulus.length >= MAX_VOULUS) return false;
  const memeCote = voulus.filter(
    (w) => affixes.find((x) => cleAffixe(x) === cleAffixe(w))?.slot === a.slot,
  ).length;
  return memeCote < parCote;
}

/** Groupes d'exclusion d'un affixe (le sien, plus ceux d'un Alloy hybride). */
const groupesDe = (a: ForgeAffix): number[] => a.groupes ?? [a.group];

/** Les deux affixes partagent-ils un groupe d'exclusion (un objet ne peut pas porter les deux) ? */
export function sExcluent(a: ForgeAffix, b: ForgeAffix): boolean {
  if (cleAffixe(a) === cleAffixe(b)) return false;
  const g = groupesDe(b);
  return groupesDe(a).some((x) => g.includes(x));
}

/**
 * Voulu déjà coché qui exclut l'affixe `a` (même groupe d'exclusion), ou `undefined` : le panneau grise
 * alors `a` plutôt que de laisser le calcul refuser l'objectif.
 */
export function exclusPar(
  affixes: ForgeAffix[],
  voulus: ForgeWanted[],
  a: ForgeAffix,
): ForgeAffix | undefined {
  for (const w of voulus) {
    const x = affixes.find((y) => cleAffixe(y) === cleAffixe(w));
    if (x && sExcluent(a, x)) return x;
  }
  return undefined;
}

/**
 * Paires de voulus qui s'excluent (objectif repris d'un plan enregistré, d'un objet de départ ou d'une
 * autre base) : à signaler avant le calcul.
 */
export function conflitsVoulus(
  affixes: ForgeAffix[],
  voulus: ForgeWanted[],
): [ForgeAffix, ForgeAffix][] {
  const choisis = voulus
    .map((w) => affixes.find((y) => cleAffixe(y) === cleAffixe(w)))
    .filter((x): x is ForgeAffix => Boolean(x));
  const paires: [ForgeAffix, ForgeAffix][] = [];
  choisis.forEach((a, i) =>
    choisis.slice(i + 1).forEach((b) => {
      if (sExcluent(a, b)) paires.push([a, b]);
    }),
  );
  return paires;
}

/** Libellé d'une nature de mod voulu. */
export const NATURE_LABEL: Record<ForgeNature, string> = {
  fracture: nt("fracturé"),
  desacralise: nt("désacralisé"),
  essence: nt("par Essence"),
};

/** Famille d'un mod : celle donnée par le moteur, sinon déduite des drapeaux (anciennes réponses). */
export function origineAffixe(a: ForgeAffix): ForgeOrigine {
  if (a.origine) return a.origine;
  if (a.conquerant) return "conquerant";
  if (a.desecre) return "desecre";
  if (a.essence) return "essence";
  return "base";
}

/** Nom de chaque famille de mods, écrit sur la ligne du mod et dans le filtre. */
export const ORIGINE_LABEL: Record<ForgeOrigine, string> = {
  base: nt("Base"),
  essence: "Essence",
  desecre: nt("Désécré"),
  breach: "Breach",
  conquerant: "Bloodvial",
  influence: nt("Influence"),
  fossile: nt("Fossile"),
  voile: nt("Voilé"),
};

/** Ordre des familles dans le filtre. */
export const ORIGINES: ForgeOrigine[] = [
  "base",
  "influence",
  "essence",
  "fossile",
  "voile",
  "desecre",
  "breach",
  "conquerant",
];

/** Familles présentes parmi les mods d'une base, dans l'ordre du filtre. */
export function originesPresentes(affixes: ForgeAffix[]): ForgeOrigine[] {
  const vues = new Set(affixes.map(origineAffixe));
  return ORIGINES.filter((o) => vues.has(o));
}

/** Libellé de la famille d'un mod : le nom de l'influence pour un mod d'influence (« Shaper »). */
export function libelleOrigine(a: ForgeAffix): string {
  const o = origineAffixe(a);
  if (o === "influence" && a.influence) return a.influence;
  return t(ORIGINE_LABEL[o]);
}

/** Libellé court d'un mod de l'objectif, avec sa nature exigée : « +# to maximum Life (fracturé) ». */
export function libelleVoulu(g: {
  label: string;
  nature?: ForgeNature;
}): string {
  const court = libelleCourt(g.label);
  return g.nature ? `${court} (${t(NATURE_LABEL[g.nature])})` : court;
}

/** Ce qu'il reste à faire sur un voulu présent dont la nature exigée n'est pas encore là. */
const NATURE_A_FAIRE: Record<ForgeNature, string> = {
  fracture: nt("à fracturer"),
  desacralise: nt("pas encore désacralisé"),
  essence: nt("pas encore par Essence"),
};

/**
 * Noms des voulus dans un état du plan. La nature exigée (« fracturé ») n'est écrite que si l'objet
 * la porte vraiment dans cet état : un mod tout juste posé par une Exalted Orb n'est pas fracturé,
 * il est « à fracturer » tant que le plan n'a pas utilisé la Fracturing Orb (ou le marquage).
 */
export function nomsVoulus(
  goal: { label: string; nature?: ForgeNature }[],
  s: ForgeItemSummary,
): string[] {
  return goal.map((g, k) => {
    const court = libelleCourt(g.label);
    if (!g.nature || !s.heldWanted.includes(k)) return court;
    const porte = {
      fracture: s.fracturedWanted,
      desacralise: s.desecratedWanted,
      essence: s.craftedWanted,
    }[g.nature];
    const texte = porte === k ? NATURE_LABEL[g.nature] : NATURE_A_FAIRE[g.nature];
    return `${court} (${t(texte)})`;
  });
}

/**
 * Voulus après le choix de la nature `nature` pour l'affixe `a`. Un objet ne porte qu'un mod fracturé,
 * qu'un mod désacralisé et qu'un mod d'Essence : la même nature quitte l'autre voulu qui l'avait.
 */
export function avecNature(
  voulus: ForgeWanted[],
  a: { group: number; family: number },
  nature: ForgeNature | undefined,
): ForgeWanted[] {
  return voulus.map((w) => {
    if (cleAffixe(w) === cleAffixe(a)) return { ...w, nature };
    return nature && w.nature === nature ? { ...w, nature: undefined } : w;
  });
}

/** Libellé d'un état abstrait : rareté, voulus présents, mauvais mods. */
export function decrireEtat(s: ForgeItemSummary, labels: string[]): string {
  const rarete = t(
    { normal: "Normal", magic: "Magique", rare: "Rare" }[s.rarity],
  );
  const parts = [rarete];
  const nom = (k: number) => labels[k] ?? `#${k + 1}`;
  if (
    s.heldWanted.length === 0 &&
    s.badPrefixes + s.badSuffixes === 0 &&
    s.blockedWanted.length === 0
  ) {
    parts.push(t("vierge"));
  }
  for (const k of s.heldWanted) parts.push(`✓ ${nom(k)}`);
  for (const k of s.blockedWanted)
    parts.push(t("tier trop bas : {mod}", { mod: nom(k) }));
  const bad = (n: number, un: string, plusieurs: string) =>
    n === 0 ? null : tn(n, un, plusieurs);
  for (const b of [
    bad(s.badPrefixes, "{n} mauvais préfixe", "{n} mauvais préfixes"),
    bad(s.badSuffixes, "{n} mauvais suffixe", "{n} mauvais suffixes"),
  ])
    if (b) parts.push(b);
  return parts.join(" · ");
}

/** « Blazing Flux : la résistance au froid devient résistance au feu », dans la langue de l'appli. */
export function texteFlux(f: ForgeFluxStep): string {
  const element = {
    feu: nt("au feu"),
    froid: nt("au froid"),
    foudre: nt("à la foudre"),
    chaos: nt("au chaos"),
  };
  return t("{flux} : la résistance {depuis} devient résistance {vers}", {
    flux: f.name,
    depuis: t(element[f.from]),
    vers: t(element[f.to]),
  });
}

/** Libellé court d'un affixe voulu (le texte du mod, sans les fourchettes). */
export function libelleCourt(texte: string): string {
  return texte
    .replace(/\(([-\d.]+)-([-\d.]+)\)/g, "#")
    .replace(/\s+/g, " ")
    .trim();
}

/**
 * Étapes du plan, des états les plus visités aux moins visités (la racine d'abord), limitées à
 * `max`. Les états au but et ceux qu'on ne visite presque jamais sont laissés de côté.
 */
export function etapes(plan: ForgePlan, max = 12): ForgeActionNode[] {
  const actions = Object.values(plan.nodes).filter(
    (n): n is ForgeActionNode => n.kind === "action",
  );
  const racine = actions.find((n) => n.id === plan.rootId);
  const autres = actions
    .filter((n) => n.id !== plan.rootId && n.expectedVisits >= 0.01)
    .sort((a, b) => b.expectedVisits - a.expectedVisits);
  return [...(racine ? [racine] : []), ...autres].slice(0, max);
}

/** Lit un prix saisi (« 1,5 » ou « 1.5 ») ; `null` si ce n'est pas un nombre positif ou nul. */
export function lirePrix(v: string): number | null {
  const t = v.trim().replace(",", ".");
  if (t === "") return null;
  const n = Number(t);
  return Number.isFinite(n) && n >= 0 ? n : null;
}

/** Date d'un relevé (secondes unix) au format court. */
export function dateReleve(secs: number | null | undefined): string {
  if (!secs) return "";
  const d = new Date(secs * 1000);
  const p = (n: number) => String(n).padStart(2, "0");
  return `${p(d.getDate())}/${p(d.getMonth() + 1)} ${p(d.getHours())}:${p(d.getMinutes())}`;
}

export type NoeudArbre = {
  id: string;
  col: number;
  row: number;
  node: ForgeActionNode | ForgeTerminalNode;
};
export type LienArbre = {
  de: string;
  vers: string;
  p: number;
  kind: "success" | "failure";
  retour: boolean;
};
export type Arbre = {
  noeuds: NoeudArbre[];
  liens: LienArbre[];
  /** Branches non dessinées par nœud (trop rares ou au-delà du plafond) : nombre et probabilité cumulée. */
  autres: Record<string, { n: number; p: number }>;
  colonnes: number;
  lignes: number;
};

/**
 * Arbre de décision du plan, en colonnes (une par étape depuis la base neuve). Chaque nœud garde
 * ses `maxBranches` branches les plus probables ; au-delà de `maxNoeuds`, les nouveaux états ne
 * sont plus dessinés (comptés dans `autres`). Les retours vers un état déjà placé (abandon puis
 * base neuve, Annulment…) sont marqués `retour`.
 */
export function arbre(plan: ForgePlan, maxBranches = 4, maxNoeuds = 28): Arbre {
  const place = new Map<string, NoeudArbre>();
  const parCol: number[] = [];
  const liens: LienArbre[] = [];
  const autres: Arbre["autres"] = {};
  const poser = (id: string, col: number) => {
    const node = plan.nodes[id];
    if (!node) return false;
    const row = parCol[col] ?? 0;
    parCol[col] = row + 1;
    place.set(id, { id, col, row, node });
    return true;
  };
  if (!poser(plan.rootId, 0))
    return { noeuds: [], liens, autres, colonnes: 0, lignes: 0 };
  const file = [plan.rootId];
  while (file.length > 0) {
    const id = file.shift()!;
    const src = place.get(id)!;
    if (src.node.kind !== "action") continue;
    const branches = src.node.branches
      .filter((b) => !(b.loopback && b.to === id))
      .sort((a, b) => b.probability - a.probability);
    let n = 0;
    let p = src.node.mergedMinorProbability;
    let nAutres = src.node.mergedMinorCount;
    for (const b of branches) {
      const deja = place.get(b.to);
      if (
        n >= maxBranches ||
        (!deja && place.size >= maxNoeuds) ||
        !plan.nodes[b.to]
      ) {
        nAutres += 1;
        p += b.probability;
        continue;
      }
      n += 1;
      if (!deja) {
        poser(b.to, src.col + 1);
        file.push(b.to);
      }
      const cible = place.get(b.to)!;
      liens.push({
        de: id,
        vers: b.to,
        p: b.probability,
        kind: b.kind,
        retour: cible.col <= src.col,
      });
    }
    if (nAutres > 0) autres[id] = { n: nAutres, p };
  }
  return {
    noeuds: [...place.values()],
    liens,
    autres,
    colonnes: parCol.length,
    lignes: Math.max(...parCol),
  };
}

/**
 * Probabilité de finir le craft en dépensant au plus `budget` (hors base neuve) : même lecture
 * prudente des quantiles que le cœur Rust (`VerifyResult::success_probability`).
 */
export function chanceSousBudget(mc: ForgeVerify, budget: number): number {
  return chanceQuantiles(
    mc.costQuantiles ?? [],
    mc.trials,
    mc.censored,
    budget,
  );
}

/**
 * Même lecture pour des quantiles quelconques (PoE 2 ou PoE 1) : `quantiles` croissants des crafts
 * aboutis, `aboutis` et `interrompus` (comptés comme des échecs).
 */
export function chanceQuantiles(
  q: number[],
  aboutis: number,
  interrompus: number,
  budget: number,
): number {
  const b = budget + Math.abs(budget) * 1e-6;
  if (q.length < 2 || !(b >= q[0]!) || !(aboutis > 0)) return 0;
  let i = 0;
  while (i + 1 < q.length && q[i + 1]! <= b) i++;
  const fini = aboutis / (aboutis + interrompus);
  return (i / (q.length - 1)) * fini;
}

/** Au-delà de cet âge (secondes), le relevé des prix est signalé comme ancien. */
export const PRIX_ANCIENS_APRES = 24 * 3600;

/**
 * Âge d'un relevé de prix (secondes unix) s'il dépasse [`PRIX_ANCIENS_APRES`], en texte court
 * (« 2 jours », « 30 h ») ; `null` si le relevé est récent ou inconnu.
 */
export function agePrixAnciens(
  releveA: number | null | undefined,
  maintenant = Date.now() / 1000,
): string | null {
  if (!releveA || !(releveA > 0)) return null;
  const age = maintenant - releveA;
  if (!(age > PRIX_ANCIENS_APRES)) return null;
  const h = Math.floor(age / 3600);
  if (h < 48) return `${h} h`;
  return t("{n} jours", { n: Math.floor(h / 24) });
}

/** Chance de finir, lisible : « 37 % », « moins de 1 % », « plus de 99 % ». */
export function formatChanceBudget(p: number): string {
  if (!(p > 0)) return "0 %";
  if (p < 0.01) return t("moins de 1 %");
  if (p > 0.99 && p < 1) return t("plus de 99 %");
  return `${Math.round(p * 100)} %`;
}

/** En dessous de cet écart relatif, crafter ou acheter revient au même. */
export const MARGE_EQUIVALENT = 0.1;

export type VerdictAchat = "crafter" | "acheter" | "equivalent";

export type ComparaisonAchat = {
  /** Coût moyen du craft, en Exalted (base neuve comprise, sauf depuis un objet). */
  coutCraft: number;
  /** Prix d'achat moins coût du craft : positif, crafter fait économiser. */
  ecart: number;
  verdict: VerdictAchat;
  /** Part des crafts simulés qui coûtent moins que l'achat ; null sans simulation. */
  chanceCraftMoinsCher: number | null;
};

/**
 * « Crafter ou acheter » : coût moyen du plan face au prix d'achat estimé (en Exalted). Les deux sont
 * des estimations ; à moins de 10 % d'écart, le verdict est « équivalent ».
 */
export function comparerAchat(
  plan: ForgePlan,
  depuisObjet: boolean,
  prixAchat: number,
): ComparaisonAchat {
  const base = depuisObjet ? 0 : plan.baseCost;
  const coutCraft = plan.expectedCost + base;
  const ecart = prixAchat - coutCraft;
  const reference = Math.max(coutCraft, prixAchat);
  const verdict: VerdictAchat =
    reference <= 0 || Math.abs(ecart) <= MARGE_EQUIVALENT * reference
      ? "equivalent"
      : ecart > 0
        ? "crafter"
        : "acheter";
  const chanceCraftMoinsCher = plan.mc
    ? chanceSousBudget(plan.mc, prixAchat - base)
    : null;
  return { coutCraft, ecart, verdict, chanceCraftMoinsCher };
}

/** Prix saisi dans la monnaie d'affichage, converti en Exalted (sans taux connu : déjà en Exalted). */
export function versExalts(v: number, a: Affichage): number {
  const taux = a.taux[a.devise];
  return a.devise === "exalt" || !(taux > 0) ? v : v * taux;
}

/** Nom court de la monnaie dans laquelle un prix se saisit. */
export function deviseSaisie(a: Affichage): string {
  const devise = a.taux[a.devise] > 0 ? a.devise : "exalt";
  return DEVISES.find((d) => d.id === devise)!.court;
}

/** Texte sans accents ni majuscules, pour la recherche d'une base. */
const sansAccents = (s: string) =>
  s.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();

/**
 * Recherche d'une base par son nom ou son type d'objet (Forge PoE 2 et PoE 1) : tous les mots
 * doivent se trouver dans « nom + type », dans n'importe quel ordre. Les noms qui commencent par la
 * recherche passent devant, puis ceux dont un mot commence par elle, puis les autres ; à égalité,
 * par niveau puis par nom.
 */
export function chercherBases<B extends { nom: string; classe: string; niveauDrop: number }>(
  bases: B[],
  requete: string,
  max = 12,
): B[] {
  const q = sansAccents(requete.trim());
  const mots = q.split(/\s+/).filter(Boolean);
  if (mots.length === 0) return [];
  const rang = (b: B) => {
    const nom = sansAccents(b.nom);
    if (nom.startsWith(q)) return 0;
    if (nom.split(/\s+/).some((m) => m.startsWith(mots[0]!))) return 1;
    return nom.includes(mots[0]!) ? 2 : 3;
  };
  return bases
    .filter((b) => {
      const cible = `${sansAccents(b.nom)} ${sansAccents(nomClasse(b.classe))} ${sansAccents(b.classe)}`;
      return mots.every((m) => cible.includes(m));
    })
    .map((b) => ({ b, r: rang(b) }))
    .sort((x, y) => x.r - y.r || x.b.niveauDrop - y.b.niveauDrop || x.b.nom.localeCompare(y.b.nom))
    .slice(0, max)
    .map((x) => x.b);
}
