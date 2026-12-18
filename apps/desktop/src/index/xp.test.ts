import { describe, expect, it } from "vitest";
import { xpCouleur, xpMarge, xpSegment } from "./xp";

const xp = (multiplicateur: number | null, marge: number | null) => ({ niveau: 60, niveauZone: 62, multiplicateur, marge });

describe("suivi d'XP", () => {
  it("couleur et conseil", () => {
    expect(xpCouleur(100)).toBe("text-signal-gain");
    expect(xpCouleur(80)).toBe("text-signal-warn");
    expect(xpCouleur(20)).toBe("text-signal-loss");
    expect(xpMarge(null)).toMatch(/inconnus/);
    expect(xpMarge(xp(100, 1))).toMatch(/Idéal/);
    expect(xpMarge(xp(100, 4))).toMatch(/Pas de pénalité/);
    expect(xpMarge(xp(60, -3))).toMatch(/trop haute/);
    expect(xpMarge(xp(60, 6))).toMatch(/trop basse/);
  });

  it("case du bandeau", () => {
    expect(xpSegment(xp(null, null))).toBeNull();
    expect(xpSegment(xp(87.5, 0))).toEqual({ label: "XP", value: "87.5 %" });
  });
});
