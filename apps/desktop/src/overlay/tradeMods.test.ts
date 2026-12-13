import { describe, expect, it } from "vitest";
import type { TradeMod } from "../bridge";
import { choices, countEnabled, formatValue, modStep, stepValue } from "./tradeMods";

const mod = (over: Partial<TradeMod>): TradeMod => ({ text: "+12 to Strength", searchable: true, enabled: true, value: 9.6, ...over });

describe("mods choisis pour la cote Alt+D", () => {
  it("ajuste la valeur par petits pas", () => {
    expect(modStep(0.8)).toBe(0.1);
    expect(modStep(9.6)).toBe(1);
    expect(modStep(80)).toBe(4);
    expect(stepValue(9.6, 1)).toBe(11);
    expect(stepValue(9.6, -1)).toBe(9);
    expect(stepValue(80, -1)).toBe(76);
    expect(stepValue(1.2, 1)).toBe(1.3);
    expect(stepValue(0.5, -1)).toBe(0.4);
    expect(stepValue(0, -1)).toBe(0);
  });

  it("n'envoie jamais un mod que le trade ne sait pas chercher", () => {
    const mods = [mod({}), mod({ text: "Ligne inconnue", searchable: false, enabled: true, value: null }), mod({ enabled: false })];
    expect(choices(mods)).toEqual([
      { enabled: true, value: 9.6 },
      { enabled: false, value: null },
      { enabled: false, value: 9.6 },
    ]);
    expect(countEnabled(mods)).toEqual({ enabled: 1, searchable: 2 });
  });

  it("affiche les valeurs sans décimales inutiles", () => {
    expect(formatValue(11)).toBe("11");
    expect(formatValue(9.6)).toBe("9.6");
    expect(formatValue(1 / 3)).toBe("0.33");
  });
});
