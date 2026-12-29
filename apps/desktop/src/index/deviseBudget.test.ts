import { describe, expect, it } from "vitest";
import { courtDevise, coursPoe1, coursPoe2, deviseEffective, disponible, lireDeviseBudget, versCalcul } from "./deviseBudget";

const poe2 = coursPoe2({ devise: "exalt", taux: { exalt: 1, chaos: 0.25, divine: 300 } });
const poe1 = coursPoe1({ devise: "chaos", divine: 180 });

describe("monnaie des budgets", () => {
  it("convertit un budget PoE 2 en Exalted au cours du marché", () => {
    expect(versCalcul(500, "poe2", "exalt", poe2)).toBe(500);
    expect(versCalcul(2, "poe2", "divine", poe2)).toBe(600);
    expect(versCalcul(40, "poe2", "chaos", poe2)).toBe(10);
  });

  it("convertit un budget PoE 1 en Chaos", () => {
    expect(versCalcul(100, "poe1", "chaos", poe1)).toBe(100);
    expect(versCalcul(3, "poe1", "divine", poe1)).toBe(540);
  });

  it("refuse une saisie vide, nulle ou négative", () => {
    expect(versCalcul(null, "poe2", "divine", poe2)).toBeNull();
    expect(versCalcul(0, "poe2", "exalt", poe2)).toBeNull();
    expect(versCalcul(-5, "poe1", "chaos", poe1)).toBeNull();
  });

  it("retombe sur la monnaie des calculs sans cours connu", () => {
    const sansCours = coursPoe2({ devise: "exalt", taux: { exalt: 1, chaos: 0, divine: 0 } });
    expect(disponible("poe2", "divine", sansCours)).toBe(false);
    expect(disponible("poe2", "exalt", sansCours)).toBe(true);
    expect(deviseEffective("poe2", "divine", sansCours)).toBe("exalt");
    expect(versCalcul(5, "poe2", "divine", sansCours)).toBe(5);
    expect(deviseEffective("poe1", "divine", coursPoe1({ devise: "divine", divine: 0 }))).toBe("chaos");
  });

  it("n'accepte que les monnaies du jeu", () => {
    expect(deviseEffective("poe1", "exalt", poe1)).toBe("chaos");
    expect(lireDeviseBudget("poe1", "exalt")).toBe("chaos");
    expect(lireDeviseBudget("poe2", "divine")).toBe("divine");
    expect(lireDeviseBudget("poe2", "mirror")).toBe("exalt");
    expect(lireDeviseBudget("poe1", null, "divine")).toBe("divine");
    expect(courtDevise("poe2", "chaos")).toBe("c");
    expect(courtDevise("poe1", "divine")).toBe("div");
  });
});
