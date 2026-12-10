import { describe, expect, it } from "vitest";
import type { ReforgeItem, ReforgeMod } from "../bridge";
import { aReforger, etiquettes, formatPerte } from "./ReforgeCard";

const mod = (m: Partial<ReforgeMod>): ReforgeMod => ({
  texte: "+90 to maximum Life",
  cote: null,
  palier: null,
  fracture: false,
  etabli: false,
  perteDps: null,
  perteEhp: 0,
  perte: 0,
  demande: null,
  ...m,
});

const objet = (mods: ReforgeMod[]): ReforgeItem => ({
  emplacement: "Helmet",
  objet: "Grim Veil",
  base: "Twig Circlet",
  mods,
  dpsCalcule: true,
  approximatif: false,
});

describe("quel mod reforger", () => {
  it("affiche une perte comme une baisse", () => {
    expect(formatPerte(4.5)).toMatch(/^−4[.,]5 %$/);
    expect(formatPerte(0)).toBe("=");
    expect(formatPerte(null)).toBe("—");
  });

  it("le premier mod qui se retire est à reforger", () => {
    const fracture = mod({ texte: "+12 to Dexterity", fracture: true });
    const vie = mod({ perte: 7 });
    expect(aReforger(objet([vie, fracture]))).toBe(vie);
    expect(aReforger(objet([fracture]))).toBeNull();
  });

  it("étiquette côté, palier, établi et fracturé", () => {
    expect(etiquettes(mod({ cote: "prefix", palier: 2 }))).toEqual(["Préfixe", "palier 2"]);
    expect(etiquettes(mod({ cote: "suffix", etabli: true, fracture: true }))).toEqual([
      "Suffixe",
      "établi",
      "fracturé, ne se retire pas",
    ]);
  });
});
