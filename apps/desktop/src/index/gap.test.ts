import { describe, expect, it } from "vitest";
import type { GapItem, GapLever, GapReport } from "../bridge";
import {
  craftSlots,
  generationSlots,
  formatGain,
  formatLeverGain,
  formatStat,
  itemSummary,
  leverGain,
  leversFor,
  modsFor,
  percentGap,
  pobSlotLabel,
  progress,
  readBudget,
  sortItems,
} from "./gap";

const item = (over: Partial<GapItem>): GapItem => ({
  slot: "Helmet",
  current: "A",
  target: "B",
  targetUnique: false,
  status: "improve",
  targetMods: 4,
  missingMods: [],
  weakerMods: [],
  ...over,
});

describe("écart actuel → cible", () => {
  it("traduit les emplacements de PoB", () => {
    expect(pobSlotLabel("Body Armour")).toBe("Armure");
    expect(pobSlotLabel("Ring 2")).toBe("Anneau droit");
    expect(pobSlotLabel("Flask 3")).toBe("Flacon 3");
    expect(pobSlotLabel("Jewel 26725")).toBe("Joyau");
    expect(pobSlotLabel("Inconnu")).toBe("Inconnu");
  });

  it("formate les chiffres et l'écart en %", () => {
    expect(formatStat(null)).toBe("—");
    expect(formatStat(2_500_000)).toMatch(/^2,5\sM$/);
    expect(percentGap(1000, 1350)).toBe("+35 %");
    expect(percentGap(1000, 800)).toBe("−20 %");
    expect(percentGap(1000, 1001)).toBe("=");
    expect(percentGap(null, 10)).toBeNull();
    expect(percentGap(0, 10)).toBeNull();
  });

  it("résume un emplacement", () => {
    expect(itemSummary(item({ status: "reached" }))).toBe("Atteint");
    expect(itemSummary(item({ missingMods: ["a", "b"], weakerMods: [{ target: "x", current: "y" }] }))).toBe(
      "2 mods manquants, 1 plus faible",
    );
    expect(itemSummary(item({ status: "otherItem", targetUnique: true, target: "Crown of Eyes" }))).toBe(
      "Unique à obtenir : Crown of Eyes",
    );
    expect(itemSummary(item({ status: "empty", current: null }))).toBe("Rien d'équipé");
  });

  it("trie les emplacements à travailler d'abord", () => {
    const items = [
      item({ slot: "Helmet", status: "reached" }),
      item({ slot: "Gloves", missingMods: ["a"] }),
      item({ slot: "Boots", missingMods: ["a", "b"] }),
      item({ slot: "Belt", status: "empty" }),
    ];
    expect(sortItems(items).map((i) => i.slot)).toEqual(["Belt", "Boots", "Gloves", "Helmet"]);
    const report = { items } as GapReport;
    expect(progress(report)).toEqual({ reached: 1, total: 4 });
  });

  it("liste les emplacements à crafter", () => {
    const items = [
      item({ slot: "Helmet", missingMods: ["a"] }),
      item({ slot: "Gloves", status: "reached" }),
      item({ slot: "Amulet", status: "otherItem", targetUnique: true }),
      item({ slot: "Boots", status: "empty", current: null }),
      item({ slot: "Belt", weakerMods: [{ target: "x", current: "y" }], missingMods: ["a", "b"] }),
    ];
    expect(craftSlots(items).map((i) => i.slot)).toEqual(["Belt", "Helmet"]);
  });

  it("garde pour le craft généré tout objet non unique de la cible, porté ou non", () => {
    const items = [
      item({ slot: "Helmet", status: "reached" }),
      item({ slot: "Amulet", targetUnique: true, target: "Astramentis" }),
      item({ slot: "Boots", status: "empty", current: null }),
      item({ slot: "Belt", target: null }),
    ];
    expect(generationSlots(items).map((i) => i.slot).sort()).toEqual(["Boots", "Helmet"]);
  });

  it("formate le gain et lit le budget", () => {
    expect(formatGain(4.5)).toBe("+4,5 %");
    expect(formatGain(12.34)).toBe("+12 %");
    expect(formatGain(0.01)).toBe("=");
    expect(formatGain(-2)).toBe("−2,0 %");
    expect(formatGain(null)).toBe("—");
    expect(readBudget("50")).toBe(50);
    expect(readBudget("12,5")).toBe(12.5);
    expect(readBudget("0")).toBeNull();
    expect(readBudget("abc")).toBeNull();
  });
});

describe("pistes par ligne de l'écart", () => {
  const gains = (over: Partial<GapLever["gains"]>): GapLever["gains"] => ({
    dps: 0,
    ehp: 0,
    life: 0,
    energyShield: 0,
    resistances: [],
    ...over,
  });
  const casque: GapLever = {
    kind: "item",
    slot: "Helmet",
    item: "Gale Crown, Voltaic Helm",
    mods: ["+90 to maximum Life", "+30% to Cold Resistance", "+12% to Fire and Cold Resistances", "+40 to maximum Energy Shield"],
    gains: gains({ life: 40, ehp: 300, resistances: [{ element: "cold", value: 30, cap: 75 }] }),
  };
  const support: GapLever = { kind: "support", skill: "Arc", support: "Controlled Destruction", gains: gains({ dps: 120 }) };
  const passif: GapLever = { kind: "passive", lines: ["12% increased Lightning Damage"], gains: gains({ dps: 300 }) };

  it("classe les changements qui font monter une ligne", () => {
    const all = [casque, support, passif];
    expect(leversFor(all, "dps")).toEqual([passif, support]);
    expect(leversFor(all, "cold")).toEqual([casque]);
    expect(leversFor(all, "fire")).toEqual([]);
    expect(leverGain(casque, "life")).toBe(40);
    expect(leverGain(casque, "chaos")).toBeNull();
    expect(leversFor(all, "dps", 1)).toEqual([passif]);
  });

  it("met en avant les mods de la stat", () => {
    expect(modsFor(casque.kind === "item" ? casque.mods : [], "cold")).toEqual([
      "+30% to Cold Resistance",
      "+12% to Fire and Cold Resistances",
    ]);
    expect(modsFor(casque.kind === "item" ? casque.mods : [], "fire")).toEqual(["+12% to Fire and Cold Resistances"]);
    expect(modsFor(casque.kind === "item" ? casque.mods : [], "life")).toEqual(["+90 to maximum Life"]);
    expect(modsFor(casque.kind === "item" ? casque.mods : [], "dps", 2)).toHaveLength(2);
  });

  it("formate le gain", () => {
    expect(formatLeverGain("dps", 412, 694)).toMatch(/^\+412 \(\+59 %\)$/);
    expect(formatLeverGain("lightning", 36, 39)).toBe("+36");
    expect(formatLeverGain("life", 40, null)).toBe("+40");
  });
});
