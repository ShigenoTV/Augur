import { describe, expect, it } from "vitest";
import { afficher, calculer, enSaisie, inserer, taper } from "./calcul";

const valeur = (texte: string) => {
  const r = calculer(texte);
  if (!r || !r.ok) throw new Error(`pas de valeur pour ${texte} : ${JSON.stringify(r)}`);
  return r.valeur;
};

describe("calculer", () => {
  it("fait les quatre opérations avec la priorité habituelle", () => {
    expect(valeur("7,23 − 3,27")).toBeCloseTo(3.96, 10);
    expect(valeur("2+3×4")).toBe(14);
    expect(valeur("(2+3)×4")).toBe(20);
    expect(valeur("10÷4")).toBe(2.5);
    expect(valeur("10/4*2")).toBe(5);
    expect(valeur("1.5 + 1,5")).toBe(3);
  });

  it("accepte les moins devant un nombre et la multiplication implicite", () => {
    expect(valeur("-3+5")).toBe(2);
    expect(valeur("2×−3")).toBe(-6);
    expect(valeur("2(3+1)")).toBe(8);
    expect(valeur("(1+1)(2+2)")).toBe(8);
  });

  it("ferme une parenthèse oubliée à la fin", () => {
    expect(valeur("(7,23−3,27")).toBeCloseTo(3.96, 10);
  });

  it("signale les calculs impossibles", () => {
    expect(calculer("")).toBeNull();
    expect(calculer("5÷0")).toEqual({ ok: false, erreur: "Division par zéro" });
    expect(calculer("3+")).toEqual({ ok: false, erreur: "Calcul incomplet" });
    expect(calculer("3)")).toEqual({ ok: false, erreur: "Parenthèse en trop" });
    expect(calculer("1,2,3")).toEqual({ ok: false, erreur: "Nombre illisible" });
    expect(calculer("alert(1)")).toEqual({ ok: false, erreur: "Caractère non permis" });
  });

  it("calcule un écart de marché en pour cent", () => {
    // Acheté 3,27, revendu 7,23 : +121 %.
    expect(valeur("(7,23−3,27)÷3,27×100")).toBeCloseTo(121.1009, 3);
  });
});

describe("affichage et saisie", () => {
  it("arrondit et groupe selon la langue", () => {
    expect(afficher(3.96, "fr-FR")).toBe("3,96");
    expect(afficher(1 / 3, "en-US")).toBe("0.3333");
    expect(afficher(12345.678, "en-US")).toBe("12,345.68");
    expect(afficher(-0.00001, "fr-FR")).toBe("0");
  });

  it("réinsère un nombre sans séparateur de milliers", () => {
    expect(enSaisie(12345.678, "fr-FR")).toBe("12345,68");
    expect(enSaisie(0.125, "en-US")).toBe("0.125");
    expect(valeur(enSaisie(12345.678, "fr-FR"))).toBe(12345.68);
  });

  it("insère un cours après un nombre comme une multiplication", () => {
    expect(inserer("", "512")).toBe("512");
    expect(inserer("3", "512")).toBe("3×512");
    expect(inserer("3+", "512")).toBe("3+512");
    expect(inserer("(2)", "512")).toBe("(2)×512");
  });

  it("garde un seul opérateur de suite et une seule virgule par nombre", () => {
    expect(taper("3+", "*")).toBe("3×");
    expect(taper("3×", "-")).toBe("3×−");
    expect(taper("3", "/")).toBe("3÷");
    expect(taper("3,2", ",")).toBe("3,2");
    expect(taper("3+", ".")).toBe("3+0,");
    expect(taper("12", "5")).toBe("125");
  });
});
