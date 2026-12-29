import { describe, expect, it } from "vitest";
import { decouperNombre, ecrireNombre } from "./retours";

describe("chiffres animés", () => {
  it("lit le nombre, ses décimales et ce qui l'entoure", () => {
    const n = decouperNombre("+12,5 ex");
    expect(n).toMatchObject({ avant: "+", nombre: 12.5, decimales: 1, sep: ",", apres: " ex" });
    expect(decouperNombre("sans chiffre")).toBeNull();
  });

  it("garde les séparateurs de milliers", () => {
    const n = decouperNombre("12\u202f345 DPS")!;
    expect(n.nombre).toBe(12345);
    expect(ecrireNombre(9876.4, n)).toBe("9\u202f876 DPS");
  });

  it("virgule de milliers en anglais", () => {
    const n = decouperNombre("12,345")!;
    expect(n.nombre).toBe(12345);
    expect(ecrireNombre(1000, n)).toBe("1,000");
  });

  it("réécrit un nombre comme le modèle", () => {
    const n = decouperNombre("3.20 div")!;
    expect(ecrireNombre(1.5, n)).toBe("1.50 div");
    expect(ecrireNombre(-2, decouperNombre("−0 %")!)).toContain("2");
  });
});
