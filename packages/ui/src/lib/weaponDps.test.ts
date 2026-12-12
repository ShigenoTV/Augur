import { describe, expect, it } from "vitest";
import { weaponDps } from "./weaponDps";

describe("weaponDps", () => {
  it("épée à deux mains : DPS, physique et élémentaire", () => {
    const d = weaponDps(
      "Item Class: Two Hand Swords\nRarity: Rare\nVortex Razor\nRippled Longsword\n--------\nPhysical Damage: 44-79 (augmented)\nFire Damage: 4-8 (augmented)\nLightning Damage: 1-8 (augmented)\nCritical Hit Chance: 8.00%\nAttacks per Second: 1.25\n",
    )!;
    expect(d.physical).toBeCloseTo(76.875);
    expect(d.elemental).toBeCloseTo((6 + 4.5) * 1.25);
    expect(d.chaos).toBe(0);
    expect(d.total).toBeCloseTo(d.physical + d.elemental);
  });

  it("plusieurs fourchettes sur une ligne (format PoE 1) et chaos", () => {
    const d = weaponDps(
      "Item Class: Bows\nRarity: Rare\nX\nY\n--------\nElemental Damage: 10-20 (augmented), 2-4 (augmented)\nChaos Damage: 5-15 (augmented)\nAttacks per Second: 2.00\r\n",
    )!;
    expect(d.elemental).toBeCloseTo(36);
    expect(d.chaos).toBeCloseTo(20);
    expect(d.physical).toBe(0);
    expect(d.total).toBeCloseTo(56);
  });

  it("pas une arme", () => {
    expect(weaponDps("Item Class: Body Armours\nRarity: Rare\nA\nB\n--------\nArmour: 486\n")).toBeNull();
    // Un mod « Adds … Damage » n'est pas une propriété de l'arme.
    expect(weaponDps("Item Class: Rings\nRarity: Rare\nA\nB\n--------\nAdds 1 to 4 Physical Damage to Attacks\n")).toBeNull();
  });
});
