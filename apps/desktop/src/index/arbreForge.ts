import { t, tn } from "@augur/ui";
import { useEffect, useState } from "react";
import type { ForgeActionNode, ForgeItemSummary, ForgePlan, ForgeSlot, ForgeTerminalNode } from "../bridge";

/**
 * Lecture du plan de la Forge pour ses deux affichages (PoE 2 et PoE 1) : « Ligne » (le chemin
 * recommandé en ligne droite, les ratés sous chaque étape) et « Arbre » (toutes les situations,
 * cases identiques fusionnées). Tout est calculé ici, sans React, pour être testé.
 */

/** Case unique de tous les abandons, et case unique de l'objectif atteint. */
export const ABANDON = "__abandon";
export const BUT = "__but";

type Noeud = ForgeActionNode | ForgeTerminalNode;

/** Identifiant affiché d'un état : les abandons et les objectifs atteints sont fusionnés. */
export function caseDe(plan: ForgePlan, id: string): string | null {
  const n = plan.nodes[id];
  if (!n) return null;
  if (n.kind === "terminal") return BUT;
  return n.action.isAbandon ? ABANDON : id;
}

/** Sorties d'un nœud regroupées par case affichée (sans les boucles sur soi-même). */
function sorties(plan: ForgePlan, id: string): { vers: string; p: number; kind: "success" | "failure" }[] {
  const n = plan.nodes[id];
  if (!n || n.kind !== "action") return [];
  const par = new Map<string, { vers: string; p: number; kind: "success" | "failure" }>();
  for (const b of n.branches) {
    if (b.to === id) continue;
    const c = caseDe(plan, b.to);
    if (c == null || c === id) continue;
    const deja = par.get(c);
    if (deja) {
      deja.p += b.probability;
      if (b.kind === "success") deja.kind = "success";
    } else par.set(c, { vers: c, p: b.probability, kind: b.kind });
  }
  return [...par.values()].sort((a, b) => b.p - a.p);
}

/**
 * Chemin recommandé : le chemin le plus probable de la racine jusqu'à l'objectif, sans abandon (le
 * produit des chances de ses étapes est le plus grand). Il passe donc par toutes les étapes que
 * l'objectif exige, par exemple la Fracturing Orb d'un mod voulu fracturé, même quand à chaque case
 * une issue voisine est plus probable. Si l'objectif n'est pas atteignable sans abandon, on suit à
 * chaque case la sortie la plus probable qui ne mène ni à un abandon ni à un état déjà parcouru.
 * Ids affichés (BUT au bout).
 */
export function cheminPrincipal(plan: ForgePlan, max = 40): string[] {
  const depart = caseDe(plan, plan.rootId);
  if (!depart) return [];
  const plusProbable = versLeBut(plan, depart);
  if (plusProbable && plusProbable.length <= max) return plusProbable;
  const chemin: string[] = [];
  const vu = new Set<string>();
  let id: string | undefined = depart;
  while (id && !vu.has(id) && chemin.length < max) {
    chemin.push(id);
    vu.add(id);
    if (id === BUT || id === ABANDON) break;
    const suite: { vers: string } | undefined = sorties(plan, id)
      .filter((s) => s.vers !== ABANDON && !vu.has(s.vers))
      .sort((a, b) => b.p - a.p || cout(plan, a.vers) - cout(plan, b.vers))[0];
    id = suite?.vers;
  }
  return chemin;
}

/** Chemin le plus probable de `depart` à BUT sans passer par un abandon (Dijkstra sur −ln p). */
function versLeBut(plan: ForgePlan, depart: string): string[] | null {
  const dist = new Map<string, number>([[depart, 0]]);
  const avant = new Map<string, string>();
  const fait = new Set<string>();
  for (;;) {
    let id: string | null = null;
    let d = Infinity;
    for (const [k, v] of dist)
      if (!fait.has(k) && (v < d || (v === d && id !== null && cout(plan, k) < cout(plan, id)))) {
        id = k;
        d = v;
      }
    if (id === null) return null;
    if (id === BUT) break;
    fait.add(id);
    for (const s of sorties(plan, id)) {
      if (s.vers === ABANDON || s.p <= 0 || fait.has(s.vers)) continue;
      const nd = d - Math.log(s.p);
      if (nd < (dist.get(s.vers) ?? Infinity) - 1e-12) {
        dist.set(s.vers, nd);
        avant.set(s.vers, id);
      }
    }
  }
  const chemin = [BUT];
  while (chemin[0] !== depart) chemin.unshift(avant.get(chemin[0]!)!);
  return chemin;
}

function cout(plan: ForgePlan, id: string): number {
  if (id === BUT) return 0;
  return plan.nodes[id]?.costToGo ?? Infinity;
}

/** Nœud du plan qui représente une case affichée (le premier abandon venu pour ABANDON). */
export function noeudDe(plan: ForgePlan, id: string): Noeud | null {
  if (id === BUT) return Object.values(plan.nodes).find((n) => n.kind === "terminal") ?? null;
  if (id === ABANDON)
    return Object.values(plan.nodes).find((n) => n.kind === "action" && n.action.isAbandon) ?? null;
  return plan.nodes[id] ?? null;
}

/** Passages moyens par craft dans une case (somme sur les états fusionnés). */
export function passages(plan: ForgePlan, id: string): number {
  return Object.values(plan.nodes)
    .filter((n) => caseDe(plan, n.id) === id)
    .reduce((t, n) => t + n.expectedVisits, 0);
}

// ---------------------------------------------------------------------------------------------
// Ligne : le chemin recommandé et, sous chaque étape, ce qui arrive quand ça rate.

export type Derivation = {
  vers: string;
  p: number;
  /** La sortie fait avancer l'objet (vert) ou reculer (rouge). */
  kind: "success" | "failure";
};
export type Station = {
  id: string;
  /** Probabilité de passer à l'étape suivante du chemin (null : dernière case). */
  pSuivante: number | null;
  derivations: Derivation[];
  /** Sorties trop rares pour être listées (sous le seuil ou fusionnées par le solveur). */
  autres: { n: number; p: number } | null;
};

export function ligne(plan: ForgePlan, seuil = 0): Station[] {
  const chemin = cheminPrincipal(plan);
  return chemin.map((id, i) => {
    const suivante = chemin[i + 1];
    const s = sorties(plan, id);
    const n = plan.nodes[id];
    let autresN = n?.kind === "action" ? n.mergedMinorCount : 0;
    let autresP = n?.kind === "action" ? n.mergedMinorProbability : 0;
    const derivations: Derivation[] = [];
    for (const d of s) {
      if (d.vers === suivante) continue;
      if (d.p < seuil) {
        autresN += 1;
        autresP += d.p;
      } else derivations.push(d);
    }
    return {
      id,
      pSuivante: suivante ? (s.find((d) => d.vers === suivante)?.p ?? null) : null,
      derivations,
      autres: autresN > 0 ? { n: autresN, p: autresP } : null,
    };
  });
}

// ---------------------------------------------------------------------------------------------
// Arbre : une case par situation, le chemin recommandé sur la première rangée.

export type CaseGraphe = { id: string; col: number; row: number };
export type LienGraphe = {
  de: string;
  vers: string;
  p: number;
  kind: "success" | "failure";
  /** Retour vers une colonne déjà passée (dessiné en arc sous l'arbre). */
  retour: boolean;
  /** Lien du chemin recommandé. */
  principal: boolean;
};
export type Graphe = {
  cases: CaseGraphe[];
  liens: LienGraphe[];
  /** Sorties non dessinées par case (sous le seuil ou au-delà du plafond) : nombre et probabilité. */
  autres: Record<string, { n: number; p: number }>;
  principal: string[];
  /** Chance d'abandonner l'objet depuis chaque case (les abandons ne sont pas dessinés en flèches). */
  abandon: Record<string, number>;
  /** Case par laquelle on arrive la première fois dans chaque case (pour surligner un chemin). */
  parent: Record<string, string>;
  colonnes: number;
  lignes: number;
};

export function graphe(plan: ForgePlan, seuil = 0, maxBranches = 4, maxCases = 20): Graphe {
  const principal = cheminPrincipal(plan);
  const pos = new Map<string, CaseGraphe>();
  const parCol: number[] = [];
  const parent: Record<string, string> = {};
  const poser = (id: string, col: number, row?: number) => {
    const r = row ?? Math.max(parCol[col] ?? 0, 1);
    parCol[col] = Math.max(parCol[col] ?? 0, r + 1);
    pos.set(id, { id, col, row: r });
  };
  principal.forEach((id, i) => {
    poser(id, i, 0);
    if (i > 0) parent[id] = principal[i - 1]!;
  });

  const liens: LienGraphe[] = [];
  const autres: Graphe["autres"] = {};
  const abandon: Record<string, number> = {};
  const file = [...principal];
  const traites = new Set<string>();
  while (file.length > 0) {
    const id = file.shift()!;
    if (traites.has(id) || id === BUT || id === ABANDON) continue;
    traites.add(id);
    const src = pos.get(id)!;
    const n = plan.nodes[id];
    let nAutres = n?.kind === "action" ? n.mergedMinorCount : 0;
    let pAutres = n?.kind === "action" ? n.mergedMinorProbability : 0;
    let dessinees = 0;
    const i = principal.indexOf(id);
    const suivante = i >= 0 ? principal[i + 1] : undefined;
    for (const s of sorties(plan, id)) {
      if (s.vers === ABANDON) {
        abandon[id] = s.p;
        continue;
      }
      const estPrincipal = s.vers === suivante;
      const deja = pos.has(s.vers);
      if (!estPrincipal && (s.p < seuil || dessinees >= maxBranches || (!deja && pos.size >= maxCases))) {
        nAutres += 1;
        pAutres += s.p;
        continue;
      }
      dessinees += 1;
      if (!pos.has(s.vers)) {
        poser(s.vers, src.col + 1);
        parent[s.vers] = id;
        file.push(s.vers);
      }
      liens.push({ de: id, vers: s.vers, p: s.p, kind: s.kind, retour: false, principal: estPrincipal });
    }
    if (nAutres > 0) autres[id] = { n: nAutres, p: pAutres };
  }

  const lignes = Math.max(1, ...parCol);
  for (const l of liens) l.retour = pos.get(l.vers)!.col <= pos.get(l.de)!.col;
  return {
    cases: [...pos.values()],
    liens,
    autres,
    principal,
    abandon,
    parent,
    colonnes: Math.max(...[...pos.values()].map((c) => c.col)) + 1,
    lignes,
  };
}

/** Cases et liens du chemin de la racine jusqu'à `id` (et `id` lui-même). */
export function cheminVers(g: Graphe, id: string): { cases: Set<string>; liens: Set<string> } {
  const cases = new Set<string>([id]);
  const liens = new Set<string>();
  let c = id;
  for (let garde = 0; g.parent[c] && garde < 60; garde++) {
    const p = g.parent[c]!;
    liens.add(`${p}>${c}`);
    cases.add(p);
    c = p;
  }
  return { cases, liens };
}

// ---------------------------------------------------------------------------------------------
// Organigramme : la question à se poser après chaque monnaie du chemin recommandé.

/** Question « si / alors » entre l'étape `de` et l'étape suivante `vers` du chemin recommandé. */
export function question(
  plan: ForgePlan,
  de: string,
  vers: string,
  labels: string[] | ((s: ForgeItemSummary) => string[]),
): string {
  if (vers === BUT) return t("Objet fini ?");
  const a = plan.nodes[de];
  const b = plan.nodes[vers];
  if (!a || !b) return t("Ça a marché ?");
  // Noms des voulus tels qu'ils sont dans l'état d'arrivée (« à fracturer » tant qu'ils ne le sont pas).
  const noms = typeof labels === "function" ? labels(b.state) : labels;
  const nom = (k: number) => noms[k] ?? `#${k + 1}`;
  const nouveau = b.state.heldWanted.find((k) => !a.state.heldWanted.includes(k));
  if (nouveau != null) return t("{mod} obtenu ?", { mod: nom(nouveau) });
  const fracture = b.state.fracturedWanted;
  if (fracture != null && fracture !== a.state.fracturedWanted) return t("{mod} obtenu ?", { mod: nom(fracture) });
  if (a.state.rarity !== b.state.rarity)
    return t("L'objet devient {rarete} ?", { rarete: t({ normal: "Normal", magic: "Magique", rare: "Rare" }[b.state.rarity]) });
  const mauvais = (x: ForgeItemSummary) => x.badPrefixes + x.badSuffixes;
  if (mauvais(b.state) < mauvais(a.state)) return t("Mauvais mod retiré ?");
  return t("Ça a marché ?");
}

// ---------------------------------------------------------------------------------------------
// Tableau : une ligne par situation de l'objet, avec la monnaie à utiliser.

export type LigneTableau = {
  id: string;
  /** Chance que la monnaie fasse avancer l'objet (vers un état moins cher à finir, ou l'objectif). */
  avance: number | null;
  /** Ligne du chemin recommandé. */
  principal: boolean;
};

/**
 * Situations du plan : en mode `chemin`, celles du chemin recommandé dans l'ordre ; sinon toutes
 * celles qu'un craft visite au moins une fois sur cent (la première case d'abord, puis les plus
 * visitées, les abandons à la fin), au plus `max`.
 */
export function tableau(plan: ForgePlan, chemin: boolean, max = 30): LigneTableau[] {
  const principal = cheminPrincipal(plan).filter((id) => id !== BUT && id !== ABANDON);
  const surChemin = new Set(principal);
  const avance = (id: string): number | null => {
    const n = plan.nodes[id];
    if (!n || n.kind !== "action" || n.action.isAbandon) return null;
    let p = 0;
    for (const b of n.branches) {
      if (b.to === id) continue;
      const c = plan.nodes[b.to];
      if (c && (c.kind === "terminal" || c.costToGo < n.costToGo - 1e-9)) p += b.probability;
    }
    return p;
  };
  const ids = chemin
    ? principal
    : [
        plan.rootId,
        ...Object.values(plan.nodes)
          .filter((n) => n.kind === "action" && n.id !== plan.rootId && n.expectedVisits >= 0.01)
          // Les abandons après les situations où l'on crafte encore.
          .sort(
            (a, b) =>
              Number(a.kind === "action" && a.action.isAbandon) - Number(b.kind === "action" && b.action.isAbandon) ||
              b.expectedVisits - a.expectedVisits,
          )
          .map((n) => n.id),
      ].slice(0, max);
  return ids.map((id) => ({ id, avance: avance(id), principal: surChemin.has(id) }));
}

// ---------------------------------------------------------------------------------------------
// Cases : étiquettes de l'état de l'objet et pastille de la monnaie.

export type Etiquette = {
  texte: string;
  ton: "neutre" | "voulu" | "mauvais";
  /** Préfixe ou suffixe du mod voulu (repère « P » / « S » dans la case). */
  cote?: ForgeSlot;
};

/**
 * Étiquettes d'un état : rareté, voulus présents (préfixes d'abord, chacun avec son côté), tiers trop
 * bas, mauvais mods. `cotes` : côté de chaque voulu, dans l'ordre de l'objectif.
 */
export function etiquettes(s: ForgeItemSummary, labels: string[], cotes: (ForgeSlot | undefined)[] = []): Etiquette[] {
  const nom = (k: number) => labels[k] ?? `#${k + 1}`;
  const rang = (k: number) => (cotes[k] === "suffix" ? 1 : 0);
  const parCote = (ks: number[]) => [...ks].sort((a, b) => rang(a) - rang(b));
  const out: Etiquette[] = [
    { texte: t({ normal: "Normal", magic: "Magique", rare: "Rare" }[s.rarity]), ton: "neutre" },
  ];
  if (s.heldWanted.length === 0 && s.badPrefixes + s.badSuffixes === 0 && s.blockedWanted.length === 0)
    out.push({ texte: t("vierge"), ton: "neutre" });
  for (const k of parCote(s.heldWanted)) out.push({ texte: `✓ ${nom(k)}`, ton: "voulu", cote: cotes[k] });
  for (const k of parCote(s.blockedWanted))
    out.push({ texte: t("tier trop bas : {mod}", { mod: nom(k) }), ton: "mauvais", cote: cotes[k] });
  if (s.badPrefixes > 0) out.push({ texte: tn(s.badPrefixes, "{n} mauvais préfixe", "{n} mauvais préfixes"), ton: "mauvais" });
  if (s.badSuffixes > 0) out.push({ texte: tn(s.badSuffixes, "{n} mauvais suffixe", "{n} mauvais suffixes"), ton: "mauvais" });
  return out;
}

const PASTILLES: [RegExp, string, string][] = [
  [/transmut/i, "Tr", "#7cc4ff"],
  [/augment/i, "Au", "#9ad0ff"],
  [/regal/i, "Rg", "#6fd3c8"],
  [/exalt/i, "Ex", "#f2b84b"],
  [/chaos/i, "Ch", "#e58a5b"],
  [/alchemy/i, "Al", "#f0d36b"],
  [/annul/i, "An", "#d9d3c4"],
  [/scour/i, "Sc", "#b9b0a1"],
  [/essence/i, "Es", "#c88cff"],
  [/jawbone|collarbone|rib|bone/i, "Os", "#e8dcc0"],
  [/fossil|resonator/i, "Fo", "#c9a27a"],
  [/omen/i, "Om", "#a7b7ff"],
  [/divine/i, "Dv", "#f7e08a"],
  [/vaal|corrupt/i, "Va", "#ff6b6b"],
  [/fractur/i, "Fr", "#9fe3ff"],
  [/reforge|harvest|augment.*lifeforce/i, "Hv", "#8fd18f"],
  [/flux/i, "Fx", "#80e0d0"],
  [/alteration/i, "Ar", "#8ab4ff"],
  [/catalyst/i, "Ca", "#e5c07b"],
];

/** Pastille de couleur et abréviation d'une monnaie, à partir de son nom. */
export function pastille(label: string): { abr: string; couleur: string } {
  for (const [re, abr, couleur] of PASTILLES) if (re.test(label)) return { abr, couleur };
  const lettres = label.replace(/^(Greater|Perfect|Lesser|Orb of|Orbs of)\s+/i, "").replace(/[^A-Za-z]/g, "");
  return { abr: (lettres.slice(0, 2) || "?").replace(/^./, (c) => c.toUpperCase()), couleur: "#e0b061" };
}

// ---------------------------------------------------------------------------------------------
// Réglage : affichage préféré, partagé entre fenêtres (événement `storage`).

export type VueArbre = "ligne" | "arbre" | "tableau" | "organigramme";
const CLE_VUE = "augur.forge.vueArbre";

export function lireVueArbre(brut: string | null): VueArbre {
  return brut === "arbre" || brut === "tableau" || brut === "organigramme" ? brut : "ligne";
}

function chargerVue(): VueArbre {
  try {
    return lireVueArbre(localStorage.getItem(CLE_VUE));
  } catch {
    return "ligne";
  }
}

export function useVueArbre(): [VueArbre, (v: VueArbre) => void] {
  const [vue, setVue] = useState<VueArbre>(chargerVue);
  useEffect(() => {
    const sync = (e: StorageEvent) => {
      if (e.key === CLE_VUE) setVue(lireVueArbre(e.newValue));
    };
    const local = () => setVue(chargerVue());
    window.addEventListener("storage", sync);
    window.addEventListener("augur-vue-arbre", local);
    return () => {
      window.removeEventListener("storage", sync);
      window.removeEventListener("augur-vue-arbre", local);
    };
  }, []);
  const choisir = (v: VueArbre) => {
    setVue(v);
    try {
      localStorage.setItem(CLE_VUE, v);
    } catch {
      // Stockage indisponible : le choix vaut pour cette session seulement.
    }
    // Même fenêtre (Réglages et Forge ouverts ensemble) : l'événement `storage` ne s'y déclenche pas.
    window.dispatchEvent(new Event("augur-vue-arbre"));
  };
  return [vue, choisir];
}
