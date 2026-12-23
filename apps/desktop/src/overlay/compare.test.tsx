import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import type { ItemDelta } from "@augur/ui";
import { ComparePanel } from "./ComparePanel";
import { comparable, compareRows, nextComparison, rowBetter, slotFamily, type CompareEntry } from "./compare";

const delta = (over: Partial<ItemDelta> = {}): ItemDelta => ({
  slot: "ring1",
  equippedName: "Vieil anneau",
  weaponSet: null,
  support: "approximate",
  skill: "Arc",
  dps: { before: 1000, after: 1100 },
  ehp: { before: 5000, after: 5000 },
  resistances: [
    { element: "fire", before: 75, after: 75, cap: 75 },
    { element: "cold", before: 40, after: 40, cap: 75 },
    { element: "lightning", before: 60, after: 60, cap: 75 },
    { element: "chaos", before: 0, after: 0, cap: 75 },
  ],
  spirit: null,
  mechanics: [],
  computeMs: 5,
  ...over,
});

const entry = (key: string, d: ItemDelta, game: "poe1" | "poe2" = "poe2"): CompareEntry => ({ key, name: key, game, delta: d });

describe("comparaison de deux objets copiés", () => {
  it("un anneau se compare à un anneau, quel que soit le doigt", () => {
    expect(slotFamily("ring2")).toBe("ring");
    expect(comparable(entry("A", delta()), entry("B", delta({ slot: "ring2" })))).toBe(true);
    expect(comparable(entry("A", delta()), entry("B", delta({ slot: "helmet" })))).toBe(false);
  });

  it("refuse le même objet, un autre jeu, un objet non supporté, une autre compétence ou un autre build", () => {
    expect(comparable(entry("A", delta()), entry("A", delta()))).toBe(false);
    expect(comparable(entry("A", delta()), entry("B", delta(), "poe1"))).toBe(false);
    expect(comparable(entry("A", delta()), entry("B", delta({ support: "unsupported" })))).toBe(false);
    expect(comparable(entry("A", delta()), entry("B", delta({ skill: "Spark" })))).toBe(false);
    // Personnage réimporté entre les deux copies : le DPS de départ a changé.
    expect(comparable(entry("A", delta()), entry("B", delta({ dps: { before: 1200, after: 1300 } })))).toBe(false);
    // Recalcul de PoB : quelques centièmes d'écart ne comptent pas.
    expect(comparable(entry("A", delta()), entry("B", delta({ dps: { before: 1000.01, after: 900 } })))).toBe(true);
  });

  it("met côte à côte DPS, EHP et les résistances qui diffèrent", () => {
    const a = delta({
      dps: { before: 1000, after: 1100 },
      ehp: { before: 5000, after: 5400 },
      resistances: [
        { element: "fire", before: 75, after: 75, cap: 75 },
        { element: "cold", before: 40, after: 70, cap: 75 },
        { element: "lightning", before: 60, after: 60, cap: 75 },
        { element: "chaos", before: 0, after: 0, cap: 75 },
      ],
    });
    const b = delta({ dps: { before: 1000, after: 1210 }, ehp: { before: 5000, after: 5100 } });
    const rows = compareRows(a, b);
    expect(rows).toEqual([
      { stat: "dps", reference: 1100, current: 1210 },
      { stat: "ehp", reference: 5400, current: 5100 },
      { stat: "cold", reference: 70, current: 40, cap: 75 },
    ]);
    expect(rows.map(rowBetter)).toEqual([true, false, false]);
  });

  it("PoE 1 : une résistance absente d'un delta n'a pas bougé", () => {
    const a = delta({ resistances: [{ element: "fire", before: 30, after: 60, cap: 75 }] });
    const b = delta({ resistances: [{ element: "cold", before: 50, after: 75, cap: 75 }] });
    expect(compareRows(a, b).slice(2)).toEqual([
      { stat: "fire", reference: 60, current: 30, cap: 75 },
      { stat: "cold", reference: 50, current: 75, cap: 75 },
    ]);
  });

  it("au-delà du plafond, une résistance ne gagne plus rien", () => {
    expect(rowBetter({ stat: "fire", reference: 80, current: 90, cap: 75 })).toBeNull();
    expect(rowBetter({ stat: "fire", reference: 70, current: 90, cap: 75 })).toBe(true);
    expect(rowBetter({ stat: "dps", reference: 1000, current: 1000.2 })).toBeNull();
  });

  it("compare à l'objet copié avant, ou à la référence fixée", () => {
    const a = entry("A", delta());
    const b = entry("B", delta({ slot: "ring2" }));
    const c = entry("C", delta());
    const casque = entry("H", delta({ slot: "helmet" }));
    expect(nextComparison(a, null, null)).toEqual({ reference: null, previous: a });
    expect(nextComparison(b, a, null)).toEqual({ reference: a, previous: b });
    // Référence fixée : C est comparé à A, pas à B.
    expect(nextComparison(c, b, a).reference).toBe(a);
    // Objet d'un autre emplacement : pas de comparaison, mais il devient le précédent.
    expect(nextComparison(casque, c, null)).toEqual({ reference: null, previous: casque });
  });
});

describe("panneau de comparaison", () => {
  const a = entry("Anneau A", delta({ dps: { before: 1000, after: 1100 } }));
  const b = entry("Anneau B", delta({ slot: "ring2", dps: { before: 1000, after: 1210 } }));

  it("affiche les deux objets, l'écart et le bouton de référence", () => {
    const html = renderToStaticMarkup(<ComparePanel reference={a} current={b} locked={null} onLock={() => {}} onUnlock={() => {}} />);
    expect(html).toContain("Comparé à l&#x27;objet copié avant");
    expect(html).toContain("Anneau A");
    expect(html).toContain("Anneau B");
    expect(html).toMatch(/\+10,0\s?%/);
    expect(html).toContain("Mêmes résistances");
    expect(html).toContain("Comparer les suivants à cet objet");
    expect(html).not.toContain("retirer la référence");
  });

  it("signale une référence fixée qui ne se compare pas à l'objet copié", () => {
    const html = renderToStaticMarkup(<ComparePanel reference={null} current={b} locked={a} onLock={() => {}} onUnlock={() => {}} />);
    expect(html).toContain("Référence : Anneau A (pas comparable");
    expect(html).toContain("retirer la référence");
  });
});
