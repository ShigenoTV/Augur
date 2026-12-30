import { describe, expect, it } from "vitest";
import type { ForgeActionNode } from "../bridge";
import { repartDUneBase } from "./DecisionTree";

const noeud = (label: string, isAbandon = false) =>
  ({ kind: "action", action: { id: label, label, unitCost: 0, isAbandon } }) as unknown as ForgeActionNode;

describe("bouton « Acheter la base »", () => {
  it("sur les cases où l'on repart d'une base neuve (PoE 2 et PoE 1)", () => {
    expect(repartDUneBase(noeud("Repartir d'une base neuve", true))).toBe(true);
    expect(repartDUneBase(noeud("Nouvelle base (l'objet fracturé est laissé)"))).toBe(true);
    expect(repartDUneBase(noeud("Nouvelle base (l'objet corrompu est laissé)"))).toBe(true);
    expect(repartDUneBase(noeud("Exalted Orb"))).toBe(false);
    expect(repartDUneBase(null)).toBe(false);
  });
});
