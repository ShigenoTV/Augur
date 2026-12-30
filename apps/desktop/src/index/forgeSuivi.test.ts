import { describe, expect, it } from "vitest";
import type { ForgeHistory, ForgeHistoryEntry } from "../bridge";
import { cleSuivi } from "./ForgeCard";

const entree = (id: number, calculeA: number) =>
  ({ id, calculeA, baseNom: "Base", labels: [], cout: 1, demande: {} }) as unknown as ForgeHistoryEntry;

describe("cleSuivi", () => {
  it("vaut null sans plan suivi", () => {
    expect(cleSuivi({ entrees: [entree(1, 10)], suivi: null })).toBeNull();
  });

  it("change quand le même plan est recalculé (suivi de nouveau depuis Copilot)", () => {
    const avant: ForgeHistory = { entrees: [entree(1, 10), entree(2, 20)], suivi: 2 };
    const apres: ForgeHistory = { entrees: [entree(2, 30), entree(1, 10)], suivi: 2 };
    expect(cleSuivi(avant)).toBe("2:20");
    expect(cleSuivi(apres)).not.toBe(cleSuivi(avant));
  });
});
