import { describe, expect, it } from "vitest";
import type { ItemMod } from "../types";
import { totalResistance } from "./totalResistance";

const mod = (text: string): ItemMod => ({ text, kind: "explicit", affix: null, tier: null, statIds: [], values: [] });

describe("totalResistance", () => {
  it("additionne les résistances comme le trade", () => {
    expect(
      totalResistance([
        mod("95% increased Armour and Energy Shield"),
        mod("+34 to Spirit"),
        mod("+35% to Fire Resistance"),
        mod("+17% to Cold Resistance"),
      ]),
    ).toBe(52);
  });

  it("résistances multiples, chaos et réductions", () => {
    expect(
      totalResistance([
        mod("+10% to all Elemental Resistances"),
        mod("+12% to Fire and Lightning Resistances"),
        mod("+13% to Chaos Resistance"),
        mod("-5% to Cold Resistance"),
        mod("+2% to Maximum Fire Resistance"),
      ]),
    ).toBe(30 + 24 + 13 - 5);
  });

  it("texte avancé (Ctrl+Alt+C)", () => {
    expect(totalResistance([mod("+35(30-35)% to Fire Resistance"), mod("+10(8-12)% to all Elemental Resistances")])).toBe(65);
  });

  it("aucune résistance", () => {
    expect(totalResistance([mod("+107 to maximum Life")])).toBeNull();
  });
});
