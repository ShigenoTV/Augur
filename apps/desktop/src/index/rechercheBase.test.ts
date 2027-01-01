import { describe, expect, it } from "vitest";
import { chercherBases } from "./forge";

const b = (id: string, nom: string, classe: string, niveauDrop = 1) => ({ id, nom, classe, niveauDrop });
const BASES = [
  b("1", "Ornate Cuffs", "Gloves", 75),
  b("2", "Rope Cuffs", "Gloves", 10),
  b("3", "Stocky Mitts", "Gloves", 20),
  b("4", "Shrine Sceptre", "Sceptre", 40),
  b("5", "Vaal Regalia", "Body Armour", 68),
  b("6", "Cuffed Boots", "Boots", 5),
  b("7", "Grand Life Flask", "LifeFlask", 30),
];

describe("recherche d'une base dans la Forge", () => {
  it("vide : aucun résultat", () => {
    expect(chercherBases(BASES, "  ")).toEqual([]);
  });

  it("trouve par morceau de nom, sans majuscules ni accents", () => {
    expect(chercherBases(BASES, "CUFF").map((x) => x.id)).toEqual(["6", "2", "1"]);
    expect(chercherBases(BASES, "régalia").map((x) => x.id)).toEqual(["5"]);
  });

  it("nom qui commence par la recherche d'abord, puis mot qui commence, puis le reste", () => {
    expect(chercherBases(BASES, "cuffs").map((x) => x.id)).toEqual(["2", "1"]);
    expect(chercherBases(BASES, "r").map((x) => x.id)[0]).toBe("2");
  });

  it("trouve par type d'objet et combine les mots dans n'importe quel ordre", () => {
    expect(chercherBases(BASES, "sceptre").map((x) => x.id)).toEqual(["4"]);
    expect(chercherBases(BASES, "gloves mitts").map((x) => x.id)).toEqual(["3"]);
    expect(chercherBases(BASES, "life flask").map((x) => x.id)).toEqual(["7"]);
  });

  it("limite le nombre de résultats", () => {
    expect(chercherBases(BASES, "o", 2)).toHaveLength(2);
  });
});
