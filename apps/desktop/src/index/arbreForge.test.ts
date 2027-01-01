import { describe, expect, it } from "vitest";
import type { ForgePlan } from "../bridge";
import { ABANDON, BUT, cheminPrincipal, cheminVers, etiquettes, graphe, ligne, lireVueArbre, pastille, question, tableau } from "./arbreForge";

const etat = { rarity: "normal" as const, heldWanted: [], blockedWanted: [], fracturedWanted: null, badPrefixes: 0, badSuffixes: 0 };
const action = (id: string, branches: [string, number, ("success" | "failure")?][], abandon = false) => ({
  kind: "action" as const,
  id,
  stateKey: id,
  state: etat,
  expectedVisits: 1,
  costToGo: 10,
  action: { id: abandon ? "abandon" : "x", label: id, unitCost: 1, isAbandon: abandon },
  repeat: null,
  branches: branches.map(([to, probability, kind = "success"], i) => ({
    id: `${id}-${i}`,
    kind,
    label: "",
    probability,
    to,
    loopback: to === id,
    extraCost: 0,
  })),
  mergedMinorProbability: 0,
  mergedMinorCount: 0,
});
const terminal = (id: string) => ({ kind: "terminal", id, stateKey: id, state: etat, expectedVisits: 0.5, costToGo: 0, result: "goal", note: null });

// r → a (60 %) ou b (40 %) ; a → but1 (50 %), x abandon (30 %), a lui-même (20 %) ;
// b → but2 (70 %), y abandon (25 %), c (5 %) ; c → a.
const plan = {
  rootId: "r",
  nodes: {
    r: action("r", [["a", 0.6], ["b", 0.4, "failure"]]),
    a: action("a", [["g1", 0.5], ["x", 0.3, "failure"], ["a", 0.2]]),
    b: action("b", [["g2", 0.7], ["y", 0.25, "failure"], ["c", 0.05, "failure"]]),
    c: action("c", [["a", 1]]),
    x: action("x", [["r", 1]], true),
    y: action("y", [["r", 1]], true),
    g1: terminal("g1"),
    g2: terminal("g2"),
  },
} as unknown as ForgePlan;

describe("chemin recommandé", () => {
  it("suit la sortie la plus probable sans abandon, jusqu'à la case unique de l'objectif", () => {
    expect(cheminPrincipal(plan)).toEqual(["r", "a", BUT]);
  });

  it("passe par l'étape qui fait avancer (Fracturing Orb) plutôt que par l'issue voisine plus probable", () => {
    // e (4 mods, coût restant 40) : la Fracturing Orb touche le crit voulu 1 fois sur 4 (f, reste 20) ;
    // sinon un autre mod est fracturé (z, reste 45). Avant : le chemin allait vers z et ne montrait jamais
    // la Fracturing Orb.
    const avec = (n: ReturnType<typeof action>, costToGo: number) => ({ ...n, costToGo });
    const p = {
      rootId: "e",
      nodes: {
        e: avec(action("e", [["z", 0.75, "failure"], ["f", 0.25]]), 40),
        z: avec(action("z", [["e", 0.5, "failure"], ["q", 0.5, "failure"]]), 45),
        q: avec(action("q", [["z", 1, "failure"]]), 44),
        f: avec(action("f", [["g1", 0.4], ["f2", 0.6, "failure"]]), 20),
        f2: avec(action("f2", [["f", 1]]), 22),
        g1: terminal("g1"),
      },
    } as unknown as ForgePlan;
    expect(cheminPrincipal(p)).toEqual(["e", "f", BUT]);
  });
});

describe("vue Ligne", () => {
  it("liste sous chaque étape les autres sorties, abandons fusionnés", () => {
    const l = ligne(plan);
    expect(l.map((s) => s.id)).toEqual(["r", "a", BUT]);
    expect(l[0]!.pSuivante).toBe(0.6);
    expect(l[0]!.derivations).toEqual([{ vers: "b", p: 0.4, kind: "failure" }]);
    // La boucle sur soi-même (a → a) n'est pas une dérivation.
    expect(l[1]!.derivations).toEqual([{ vers: ABANDON, p: 0.3, kind: "failure" }]);
    expect(l[2]!.pSuivante).toBeNull();
  });

  it("regroupe les sorties sous le seuil", () => {
    expect(ligne(plan, 0.5)[0]!.autres).toEqual({ n: 1, p: 0.4 });
  });
});

describe("vue Arbre", () => {
  it("met le chemin recommandé sur la première rangée, abandons en pourcentage sur chaque case", () => {
    const g = graphe(plan);
    const pos = Object.fromEntries(g.cases.map((c) => [c.id, [c.col, c.row]]));
    expect(pos.r).toEqual([0, 0]);
    expect(pos.a).toEqual([1, 0]);
    expect(pos[BUT]).toEqual([2, 0]);
    expect(pos.b).toEqual([1, 1]);
    expect(g.cases.some((c) => c.id === ABANDON || c.id === "x" || c.id === "g1")).toBe(false);
    expect(g.abandon).toEqual({ a: 0.3, b: 0.25 });
    // b → objectif va à la case fusionnée de l'objectif.
    expect(g.liens.filter((l) => l.de === "b").map((l) => l.vers).sort()).toEqual([BUT, "c"].sort());
    expect(g.liens.filter((l) => l.principal).map((l) => `${l.de}>${l.vers}`)).toEqual(["r>a", `a>${BUT}`]);
    // c → a revient vers une colonne déjà passée.
    expect(g.liens.find((l) => l.de === "c")!.retour).toBe(true);
  });

  it("cache les sorties sous le seuil, jamais celles du chemin recommandé", () => {
    const g = graphe(plan, 0.1);
    expect(g.cases.some((c) => c.id === "c")).toBe(false);
    expect(g.autres.b).toEqual({ n: 1, p: 0.05 });
  });

  it("retrouve le chemin depuis la racine jusqu'à une case", () => {
    const g = graphe(plan);
    const c = cheminVers(g, "c");
    expect([...c.cases].sort()).toEqual(["b", "c", "r"]);
    expect([...c.liens].sort()).toEqual(["b>c", "r>b"]);
  });
});

describe("vue Tableau", () => {
  it("chemin recommandé : ses situations dans l'ordre, avec la chance d'avancer", () => {
    // Coûts : r 10, a 10 → seule la sortie vers l'objectif fait avancer depuis a.
    expect(tableau(plan, true)).toEqual([
      { id: "r", avance: 0, principal: true },
      { id: "a", avance: 0.5, principal: true },
    ]);
  });

  it("toutes les situations : la première d'abord, abandons compris", () => {
    const t = tableau(plan, false);
    expect(t[0]!.id).toBe("r");
    expect(t.map((l) => l.id).sort()).toEqual(["a", "b", "c", "r", "x", "y"]);
    expect(t.find((l) => l.id === "x")!.avance).toBeNull();
  });
});

describe("vue Organigramme", () => {
  it("pose la question qui sépare une étape de la suivante", () => {
    const etats = {
      ...plan,
      nodes: {
        ...plan.nodes,
        m: { ...plan.nodes.r, id: "m", state: { ...etat, rarity: "magic" } },
        v: { ...plan.nodes.r, id: "v", state: { ...etat, rarity: "magic", heldWanted: [1] } },
      },
    } as unknown as ForgePlan;
    expect(question(etats, "r", "m", ["Vie", "Feu"])).toBe("L'objet devient Magique ?");
    expect(question(etats, "m", "v", ["Vie", "Feu"])).toBe("Feu obtenu ?");
    expect(question(etats, "v", BUT, ["Vie", "Feu"])).toBe("Objet fini ?");
    expect(question(etats, "r", "a", ["Vie", "Feu"])).toBe("Ça a marché ?");
  });
});

describe("cases et réglage", () => {
  it("pastille d'après le nom de la monnaie", () => {
    expect(pastille("Greater Exalted Orb").abr).toBe("Ex");
    expect(pastille("Essence of the Infinite").abr).toBe("Es");
    expect(pastille("Preserved Jawbone").abr).toBe("Os");
    expect(pastille("Mystery Thing").abr).toBe("My");
  });

  it("affichage Ligne par défaut, Arbre si choisi", () => {
    expect(lireVueArbre(null)).toBe("ligne");
    expect(lireVueArbre("arbre")).toBe("arbre");
    expect(lireVueArbre("tableau")).toBe("tableau");
    expect(lireVueArbre("organigramme")).toBe("organigramme");
    expect(lireVueArbre("n'importe")).toBe("ligne");
  });
});

describe("étiquettes des mods", () => {
  it("marquent préfixe / suffixe et rangent les préfixes d'abord", () => {
    const e = etiquettes({ ...etat, rarity: "rare", heldWanted: [0, 1, 2] }, ["Crit", "Vie", "Vitesse"], ["suffix", "prefix", "suffix"]);
    const voulus = e.filter((x) => x.ton === "voulu");
    expect(voulus.map((x) => [x.texte, x.cote])).toEqual([
      ["✓ Vie", "prefix"],
      ["✓ Crit", "suffix"],
      ["✓ Vitesse", "suffix"],
    ]);
  });
});
