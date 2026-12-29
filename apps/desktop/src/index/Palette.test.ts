import { describe, expect, it } from "vitest";
import { filtrerCommandes, type CommandePalette } from "./Palette";

const c = (id: string, nom: string, groupe = "Page", mots?: string): CommandePalette => ({ id, nom, groupe, mots, lancer: () => undefined });

describe("palette de commandes", () => {
  const liste = [c("forge", "Forge"), c("ligue", "Ligue souhaitée", "Réglage", "league"), c("bug", "Signaler un bug", "Action")];

  it("sans recherche, tout est proposé dans l'ordre", () => {
    expect(filtrerCommandes(liste, "  ").map((x) => x.id)).toEqual(["forge", "ligue", "bug"]);
  });

  it("cherche sans accents ni majuscules, dans le nom, le groupe et les mots", () => {
    expect(filtrerCommandes(liste, "LIGUE").map((x) => x.id)).toEqual(["ligue"]);
    expect(filtrerCommandes(liste, "league").map((x) => x.id)).toEqual(["ligue"]);
    expect(filtrerCommandes(liste, "reglage").map((x) => x.id)).toEqual(["ligue"]);
    expect(filtrerCommandes(liste, "bug action").map((x) => x.id)).toEqual(["bug"]);
    expect(filtrerCommandes(liste, "craft")).toEqual([]);
  });

  it("le nom passe avant les mots", () => {
    const l = [c("reglages", "Réglages", "Page", "langue ligue raccourcis"), c("ligue", "Ligue souhaitée", "Réglage")];
    expect(filtrerCommandes(l, "ligue").map((x) => x.id)).toEqual(["ligue", "reglages"]);
  });
});
