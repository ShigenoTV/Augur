import { describe, expect, it } from "vitest";
import { formatChaos } from "./StashCard";

describe("formatChaos", () => {
  it("ajoute les Divines au-delà d'une demie", () => {
    expect(formatChaos(30, 78)).toBe("30 c");
    expect(formatChaos(156, 78)).toBe("156 c (2 div)");
    expect(formatChaos(156, null)).toBe("156 c");
  });
});

import { tracer, valeursOnglets } from "./StashHistory";

const releve = (at: string, chaos: number, onglets: { index: number; nom: string; chaos: number; objets: number }[] = []) => ({
  at,
  ligue: "Standard",
  chaos,
  coursDivine: null,
  onglets,
  lignes: [],
  nonCotes: 0,
});

describe("tracer", () => {
  it("place les relevés selon la date et la valeur", () => {
    const pts = tracer([
      releve("2026-12-04T12:00:00Z", 300),
      releve("2026-12-04T10:00:00Z", 100),
      releve("2026-12-04T11:00:00Z", 200),
    ]);
    expect(pts.map((p) => [p.x, p.y])).toEqual([
      [0, 0],
      [0.5, 0.5],
      [1, 1],
    ]);
  });
  it("garde une série plate au milieu", () => {
    expect(tracer([releve("2026-12-04T10:00:00Z", 5)])[0]).toMatchObject({ x: 0.5, y: 0.5 });
    expect(tracer([])).toEqual([]);
  });
});

describe("valeursOnglets", () => {
  it("trie par valeur et donne l'écart sur le relevé précédent", () => {
    const avant = releve("a", 0, [{ index: 0, nom: "Devises", chaos: 100, objets: 3 }]);
    const apres = releve("b", 0, [
      { index: 0, nom: "Devises", chaos: 150, objets: 3 },
      { index: 4, nom: "Cartes", chaos: 400, objets: 9 },
    ]);
    const v = valeursOnglets(apres, avant);
    expect(v.map((o) => [o.nom, o.ecart])).toEqual([
      ["Cartes", null],
      ["Devises", 50],
    ]);
    expect(valeursOnglets(apres, null)[1]?.ecart).toBeNull();
  });
});

import { plusChers } from "./StashHistory";

describe("plusChers", () => {
  const lignes = [
    { nom: "Chaos Orb", quantite: 800, chaos: 800 },
    { nom: "Mirror Shard", quantite: 1, chaos: 550 },
    { nom: "Divine Orb", quantite: 3, chaos: 630 },
  ];
  it("trie par valeur totale ou par prix à l'unité", () => {
    expect(plusChers(lignes, "total").map((l) => l.nom)).toEqual(["Chaos Orb", "Divine Orb", "Mirror Shard"]);
    expect(plusChers(lignes, "unite").map((l) => [l.nom, l.unite])).toEqual([
      ["Mirror Shard", 550],
      ["Divine Orb", 210],
      ["Chaos Orb", 1],
    ]);
  });
  it("garde au plus n objets", () => {
    expect(plusChers(lignes, "total", 2)).toHaveLength(2);
  });
});

import { ongletsObjet } from "./StashHistory";

describe("ongletsObjet", () => {
  it("affiche les onglets de l'objet, puis le nombre restant", () => {
    expect(ongletsObjet(["Devises"])).toBe("Devises");
    expect(ongletsObjet(["Devises", "Vrac"])).toBe("Devises, Vrac");
    expect(ongletsObjet(["Devises", "Vrac", "#8", "Butin"])).toBe("Devises, Vrac +2");
  });
  it("met un tiret pour les anciens relevés", () => {
    expect(ongletsObjet(undefined)).toBe("—");
    expect(ongletsObjet([])).toBe("—");
  });
});
