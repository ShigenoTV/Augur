import { describe, expect, it } from "vitest";
import { EDITION_VIDE } from "../bridge";
import { ajouter, estVide, parGenre, qualiteSuivante, retirer } from "./edition";

describe("éditeur de la cote", () => {
  it("ajoute et retire des runes, six au plus", () => {
    let e = EDITION_VIDE;
    for (let i = 0; i < 8; i++) e = ajouter(e, `R${i}`);
    expect(e.augments).toHaveLength(6);
    e = retirer(e, 0);
    expect(e.augments[0]).toBe("R1");
    expect(estVide(EDITION_VIDE)).toBe(true);
  });

  it("qualité bornée, revenue à celle de l'objet = sans changement", () => {
    let e = qualiteSuivante(EDITION_VIDE, 19, 1);
    expect(e.qualite).toBe(20);
    expect(qualiteSuivante(e, 19, 1).qualite).toBe(20);
    expect(qualiteSuivante(e, 19, -1).qualite).toBe(null);
    expect(qualiteSuivante(EDITION_VIDE, 0, -1).qualite).toBe(null);
  });

  it("regroupe par genre", () => {
    const g = parGenre([
      { nom: "A", genre: "Rune", niveau: 1, lignes: [] },
      { nom: "B", genre: "Idol", niveau: 1, lignes: [] },
      { nom: "C", genre: "Rune", niveau: 2, lignes: [] },
    ]);
    expect(g.map(([k, v]) => [k, v.length])).toEqual([
      ["Rune", 2],
      ["Idol", 1],
    ]);
  });
});
