import { describe, expect, it } from "vitest";
import type { ForgeAffix, ForgePlan, ForgeVerify } from "../bridge";
import {
  avecNature,
  libelleOrigine,
  origineAffixe,
  originesPresentes,
  libelleVoulu,
  nomsVoulus,
  agePrixAnciens,
  arbre,
  chanceQuantiles,
  chanceSousBudget,
  formatChanceBudget,
  comparerAchat,
  deviseSaisie,
  versExalts,
  basesParClasse,
  dateReleve,
  decrireEtat,
  etapes,
  formatCount,
  formatEx,
  formatPercent,
  libelleCourt,
  lirePrix,
  peutAjouter,
  exclusPar,
  conflitsVoulus,
  sExcluent,
  texteFlux,
} from "./forge";

const affixe = (group: number, slot: "prefix" | "suffix"): ForgeAffix => ({
  group,
  family: 0,
  slot,
  libelle: "",
  part: 0.1,
  essence: false,
  paliers: [],
});

describe("Forge : groupes d'exclusion", () => {
  const vitesse = { ...affixe(10, "suffix"), libelle: "#% increased Attack Speed" };
  const hybride = {
    ...affixe(20, "suffix"),
    libelle: "#% increased Attack Speed Companions have #% increased Attack Speed",
    groupes: [20, 10],
  };
  const autreFamille = { ...affixe(10, "suffix"), family: 1 };
  const dex = affixe(30, "suffix");
  const tous = [vitesse, hybride, autreFamille, dex];
  const voulu = (a: ForgeAffix) => ({ group: a.group, family: a.family, maxTier: 99 });

  it("deux mods qui partagent un groupe s'excluent (famille ou Alloy hybride)", () => {
    expect(sExcluent(vitesse, hybride)).toBe(true);
    expect(sExcluent(vitesse, autreFamille)).toBe(true);
    expect(sExcluent(hybride, dex)).toBe(false);
    expect(sExcluent(vitesse, vitesse)).toBe(false);
  });

  it("grise un mod exclu par un voulu coché, pas les autres", () => {
    const v = [voulu(vitesse)];
    expect(exclusPar(tous, v, hybride)).toBe(vitesse);
    expect(exclusPar(tous, v, autreFamille)).toBe(vitesse);
    expect(exclusPar(tous, v, dex)).toBeUndefined();
    expect(exclusPar(tous, v, vitesse)).toBeUndefined();
  });

  it("liste les voulus déjà cochés qui s'excluent", () => {
    expect(conflitsVoulus(tous, [voulu(vitesse), voulu(dex)])).toEqual([]);
    expect(
      conflitsVoulus(tous, [voulu(vitesse), voulu(dex), voulu(hybride)]),
    ).toEqual([[vitesse, hybride]]);
  });
});

describe("Forge", () => {
  it("formate les coûts en Exalted", () => {
    expect(formatEx(null)).toBe("–");
    expect(formatEx(Number.POSITIVE_INFINITY)).toBe("–");
    expect(formatEx(1.234)).toBe("1,23 ex");
    expect(formatEx(12.34)).toBe("12,3 ex");
    expect(formatEx(24122.7).replace(/\s/g, " ")).toBe("24 123 ex");
  });

  it("formate probabilités et nombres", () => {
    expect(formatPercent(0.1234)).toBe("12,3 %");
    expect(formatPercent(0.0001)).toBe("< 0,1 %");
    expect(formatCount(2.345)).toBe("2,3");
    expect(formatCount(3075.12).replace(/\s/g, " ")).toBe("3 075");
  });

  it("regroupe les bases par classe", () => {
    const b = (nom: string, classe: string) => ({ id: nom, nom, classe, niveauDrop: 1, page: "" });
    const g = basesParClasse([b("Gold Ring", "Ring"), b("Suede Bracers", "Gloves"), b("Iron Ring", "Ring")]);
    expect(g.map(([c, l]) => [c, l.length])).toEqual([
      ["Gloves", 1],
      ["Ring", 2],
    ]);
  });

  it("limite l'objectif à 3 voulus par côté et 6 en tout", () => {
    const pool = [1, 2, 3, 4].map((g) => affixe(g, "prefix")).concat([5, 6, 7, 8].map((g) => affixe(g, "suffix")));
    const w = (group: number) => ({ group, family: 0, maxTier: 255 });
    expect(peutAjouter(pool, [w(1), w(2)], pool[2]!)).toBe(true);
    expect(peutAjouter(pool, [w(1), w(2), w(3)], pool[3]!)).toBe(false);
    expect(peutAjouter(pool, [w(1), w(2), w(3)], pool[4]!)).toBe(true);
    expect(peutAjouter(pool, [w(1), w(2), w(3), w(5), w(6), w(7)], pool[7]!)).toBe(false);
  });

  it("décrit un état du plan", () => {
    const vide = { rarity: "normal" as const, heldWanted: [], blockedWanted: [], fracturedWanted: null, badPrefixes: 0, badSuffixes: 0 };
    expect(decrireEtat(vide, ["Vie"])).toBe("Normal · vierge");
    expect(decrireEtat({ ...vide, rarity: "rare", heldWanted: [0], badSuffixes: 2 }, ["Vie"])).toBe(
      "Rare · ✓ Vie · 2 mauvais suffixes",
    );
  });

  it("raccourcit le texte d'un mod", () => {
    expect(libelleCourt("+(100-119) to maximum Life")).toBe("+# to maximum Life");
    expect(libelleCourt("(41-45)% to Fire Resistance")).toBe("#% to Fire Resistance");
  });

  it("ordonne les étapes : racine puis états les plus visités", () => {
    const node = (id: string, expectedVisits: number) => ({
      kind: "action" as const,
      id,
      stateKey: id,
      state: { rarity: "normal" as const, heldWanted: [], blockedWanted: [], fracturedWanted: null, badPrefixes: 0, badSuffixes: 0 },
      expectedVisits,
      costToGo: 1,
      action: { id: "exalt", label: "Exalted Orb", unitCost: 1, isAbandon: false },
      repeat: null,
      branches: [],
      mergedMinorProbability: 0,
      mergedMinorCount: 0,
    });
    const plan = {
      rootId: "n0",
      nodes: { n0: node("n0", 1), n1: node("n1", 0.5), n2: node("n2", 3), n3: node("n3", 0.001) },
    } as unknown as ForgePlan;
    expect(etapes(plan).map((n) => n.id)).toEqual(["n0", "n2", "n1"]);
    expect(etapes(plan, 2).map((n) => n.id)).toEqual(["n0", "n2"]);
  });

  it("lit les prix saisis", () => {
    expect(lirePrix("1,5")).toBe(1.5);
    expect(lirePrix(" 3 ")).toBe(3);
    expect(lirePrix("")).toBeNull();
    expect(lirePrix("-2")).toBeNull();
    expect(lirePrix("abc")).toBeNull();
  });

  it("date un relevé", () => {
    expect(dateReleve(null)).toBe("");
    expect(dateReleve(1_762_550_000)).toMatch(/^\d{2}\/\d{2} \d{2}:\d{2}$/);
  });
});

describe("arbre de décision", () => {
  const etat = { rarity: "normal" as const, heldWanted: [], blockedWanted: [], fracturedWanted: null, badPrefixes: 0, badSuffixes: 0 };
  const action = (id: string, branches: [string, number, boolean?][]) => ({
    kind: "action" as const,
    id,
    stateKey: id,
    state: etat,
    expectedVisits: 1,
    costToGo: 10,
    action: { id: "x", label: id, unitCost: 1, isAbandon: false },
    repeat: null,
    branches: branches.map(([to, probability, loopback = false], i) => ({
      id: `${id}-${i}`,
      kind: to === "goal" ? ("success" as const) : ("failure" as const),
      label: "",
      probability,
      to,
      loopback,
      extraCost: 0,
    })),
    mergedMinorProbability: 0,
    mergedMinorCount: 0,
  });
  const plan = {
    rootId: "r",
    nodes: {
      r: action("r", [["a", 0.5], ["b", 0.3], ["c", 0.15], ["d", 0.04], ["e", 0.01]]),
      a: action("a", [["goal", 0.6], ["ab", 0.4]]),
      ab: action("ab", [["r", 1, true]]),
      b: action("b", [["b", 0.5, true], ["goal", 0.5]]),
      c: action("c", [["a", 1]]),
      d: action("d", []),
      e: action("e", []),
      goal: { kind: "terminal", id: "goal", stateKey: "g", state: etat, expectedVisits: 1, costToGo: 0, result: "goal", note: null },
    },
  } as unknown as ForgePlan;

  it("place les états en colonnes et garde les branches les plus probables", () => {
    const t = arbre(plan, 4);
    const col = Object.fromEntries(t.noeuds.map((n) => [n.id, n.col]));
    expect(col).toEqual({ r: 0, a: 1, b: 1, c: 1, d: 1, goal: 2, ab: 2 });
    expect(t.autres.r).toEqual({ n: 1, p: 0.01 });
    // Boucle sur soi-même (essais répétés) : pas de lien dessiné.
    expect(t.liens.some((l) => l.de === "b" && l.vers === "b")).toBe(false);
    // Abandon puis base neuve, et c -> a (même colonne) : retours.
    expect(t.liens.filter((l) => l.retour).map((l) => `${l.de}>${l.vers}`)).toEqual(["c>a", "ab>r"]);
    expect(t.colonnes).toBe(3);
    expect(t.lignes).toBe(4);
  });

  it("plafonne le nombre d'états dessinés", () => {
    const t = arbre(plan, 4, 3);
    expect(t.noeuds.map((n) => n.id)).toEqual(["r", "a", "b"]);
    expect(t.autres.r).toEqual({ n: 3, p: 0.2 });
  });
});

describe("crafter ou acheter", () => {
  // 201 quantiles (0 %, 0,5 %, …, 100 %) d'un coût qui monte de 0 à 200 ex.
  const mc: ForgeVerify = {
    trials: 1000,
    meanCost: 100,
    medianCost: 100,
    p90Cost: 180,
    p99Cost: 198,
    meanSteps: 10,
    meanAbandons: 1,
    censored: 0,
    costQuantiles: Array.from({ length: 201 }, (_, i) => i),
  };
  const plan = { expectedCost: 100, baseCost: 5, mc } as unknown as ForgePlan;

  it("lit les quantiles comme le cœur Rust", () => {
    expect(chanceSousBudget(mc, -1)).toBe(0);
    expect(chanceSousBudget(mc, 100)).toBe(0.5);
    expect(chanceSousBudget(mc, 100.4)).toBe(0.5);
    expect(chanceSousBudget(mc, 500)).toBe(1);
    expect(chanceSousBudget({ ...mc, censored: 1000 }, 500)).toBe(0.5);
  });

  it("donne le verdict avec une marge de 10 %", () => {
    const acheter = comparerAchat(plan, false, 50);
    expect(acheter.coutCraft).toBe(105);
    expect(acheter.verdict).toBe("acheter");
    expect(acheter.ecart).toBe(-55);
    // 50 ex d'achat moins 5 de base : 45 ex de craft au plus.
    expect(acheter.chanceCraftMoinsCher).toBeCloseTo(45 / 200);
    expect(comparerAchat(plan, false, 300).verdict).toBe("crafter");
    expect(comparerAchat(plan, false, 110).verdict).toBe("equivalent");
    // Depuis un objet déjà en possession : pas de base neuve.
    expect(comparerAchat(plan, true, 300).coutCraft).toBe(100);
    expect(comparerAchat({ ...plan, mc: null }, false, 300).chanceCraftMoinsCher).toBeNull();
  });

  it("convertit le prix saisi dans la monnaie d'affichage", () => {
    const div = { devise: "divine" as const, taux: { exalt: 1, chaos: 0, divine: 600 } };
    expect(versExalts(2, div)).toBe(1200);
    expect(deviseSaisie(div)).toBe("div");
    const sansTaux = { devise: "chaos" as const, taux: { exalt: 1, chaos: 0, divine: 0 } };
    expect(versExalts(2, sansTaux)).toBe(2);
    expect(deviseSaisie(sansTaux)).toBe("ex");
  });
});

describe("coût moyen : budget et prix anciens", () => {
  const q = Array.from({ length: 201 }, (_, i) => i * 2);

  it("lit des quantiles PoE 1 comme ceux de PoE 2", () => {
    expect(chanceQuantiles(q, 1000, 0, 200)).toBe(0.5);
    expect(chanceQuantiles(q, 1000, 0, 1)).toBe(0);
    expect(chanceQuantiles(q, 1000, 1000, 400)).toBe(0.5);
    expect(chanceQuantiles([], 0, 0, 400)).toBe(0);
    expect(chanceQuantiles(q, 0, 10, 400)).toBe(0);
  });

  it("écrit la chance de finir", () => {
    expect(formatChanceBudget(0)).toBe("0 %");
    expect(formatChanceBudget(0.004)).toBe("moins de 1 %");
    expect(formatChanceBudget(0.374)).toBe("37 %");
    expect(formatChanceBudget(0.995)).toBe("plus de 99 %");
    expect(formatChanceBudget(1)).toBe("100 %");
  });

  it("signale un relevé de plus de 24 h", () => {
    const maintenant = 1_800_000_000;
    expect(agePrixAnciens(null, maintenant)).toBeNull();
    expect(agePrixAnciens(0, maintenant)).toBeNull();
    expect(agePrixAnciens(maintenant - 3600, maintenant)).toBeNull();
    expect(agePrixAnciens(maintenant - 24 * 3600, maintenant)).toBeNull();
    expect(agePrixAnciens(maintenant - 30 * 3600, maintenant)).toBe("30 h");
    expect(agePrixAnciens(maintenant - 3 * 24 * 3600, maintenant)).toBe("3 jours");
  });
});

describe("Flux de fin de plan", () => {
  it("décrit la conversion", () => {
    expect(
      texteFlux({
        id: "void_flux",
        name: "Void Flux",
        from: "foudre",
        to: "chaos",
        text: "",
        cost: 1,
      }),
    ).toBe("Void Flux : la résistance à la foudre devient résistance au chaos");
  });
});

describe("nature d'un mod voulu", () => {
  it("une même nature ne reste que sur un voulu", () => {
    const v = [
      { group: 1, family: 0, maxTier: 255, nature: "fracture" as const },
      { group: 2, family: 0, maxTier: 255 },
    ];
    const r = avecNature(v, { group: 2, family: 0 }, "fracture");
    expect(r[0]?.nature).toBeUndefined();
    expect(r[1]?.nature).toBe("fracture");
    const r2 = avecNature(r, { group: 2, family: 0 }, undefined);
    expect(r2[1]?.nature).toBeUndefined();
  });

  it("le libellé de l'objectif porte la nature", () => {
    expect(libelleVoulu({ label: "+(10-20) to maximum Life" })).not.toContain("(");
    expect(
      libelleVoulu({ label: "+(10-20) to maximum Life", nature: "fracture" }),
    ).toMatch(/\(fracturé\)$/);
  });

  it("un voulu n'est écrit « fracturé » dans une case que s'il l'est vraiment (bug du 01/01)", () => {
    const goal = [
      { label: "#% increased Critical Hit Chance", nature: "fracture" as const },
      { label: "#% increased Attack Speed" },
    ];
    const etat = {
      rarity: "rare" as const,
      heldWanted: [0, 1],
      blockedWanted: [],
      fracturedWanted: null,
      badPrefixes: 1,
      badSuffixes: 0,
    };
    // Après une Exalted Orb, sans Fracturing Orb : le mod est seulement « à fracturer ».
    const avant = nomsVoulus(goal, etat);
    expect(avant[0]).toBe("#% increased Critical Hit Chance (à fracturer)");
    expect(avant[1]).toBe("#% increased Attack Speed");
    expect(decrireEtat(etat, avant)).not.toContain("(fracturé)");
    // Après la Fracturing Orb.
    expect(nomsVoulus(goal, { ...etat, fracturedWanted: 0 })[0]).toBe(
      "#% increased Critical Hit Chance (fracturé)",
    );
    // Pas encore obtenu : le nom seul.
    expect(nomsVoulus(goal, { ...etat, heldWanted: [1] })[0]).toBe("#% increased Critical Hit Chance");
    // Désacralisé / Essence : idem d'après l'état.
    const g2 = [{ label: "+#% to Fire Resistance", nature: "desacralise" as const }];
    const e2 = { ...etat, heldWanted: [0] };
    expect(nomsVoulus(g2, e2)[0]).toContain("pas encore désacralisé");
    expect(nomsVoulus(g2, { ...e2, desecratedWanted: 0 })[0]).toContain("(désacralisé)");
  });
});

describe("famille des mods", () => {
  const mod = (extra: Partial<ForgeAffix>): ForgeAffix => ({
    group: 1,
    family: 1,
    slot: "prefix",
    libelle: "+# to maximum Life",
    part: 0.1,
    essence: false,
    paliers: [],
    ...extra,
  });
  it("prend la famille du moteur, sinon la déduit des drapeaux", () => {
    expect(origineAffixe(mod({ origine: "breach", desecre: true }))).toBe("breach");
    expect(origineAffixe(mod({ desecre: true }))).toBe("desecre");
    expect(origineAffixe(mod({ conquerant: true }))).toBe("conquerant");
    expect(origineAffixe(mod({ essence: true }))).toBe("essence");
    expect(origineAffixe(mod({}))).toBe("base");
  });
  it("écrit le nom de l'influence d'un mod d'influence", () => {
    expect(libelleOrigine(mod({ origine: "influence", influence: "Shaper" }))).toBe("Shaper");
  });
  it("liste les familles présentes dans l'ordre du filtre", () => {
    expect(
      originesPresentes([mod({ essence: true }), mod({}), mod({ origine: "breach" })]),
    ).toEqual(["base", "essence", "breach"]);
  });
});
