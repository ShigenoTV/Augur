import { describe, expect, it } from "vitest";
import type { ItemMod } from "@augur/ui";
import { bilan, decisionOf, isAreaItem, isMap, isWaystone, modKey, nextDecision, normaliser, toggle, waystoneMods } from "./waystone";

const mod = (text: string, kind: ItemMod["kind"] = "explicit"): ItemMod => ({ text, kind, affix: null, tier: null, statIds: [], values: [] });

describe("contrôle des Waystones", () => {
  it("reconnaît une Waystone", () => {
    expect(isWaystone({ itemClass: "Waystones" })).toBe(true);
    expect(isWaystone({ itemClass: "Bows" })).toBe(false);
  });

  it("reconnaît une carte de PoE 1, pas en PoE 2", () => {
    expect(isMap({ itemClass: "Maps" })).toBe(true);
    expect(isAreaItem({ itemClass: "Maps" }, "poe1")).toBe(true);
    expect(isAreaItem({ itemClass: "Maps" }, "poe2")).toBe(false);
    expect(isAreaItem({ itemClass: "Waystones" }, "poe1")).toBe(false);
    expect(isAreaItem({ itemClass: "Waystones" }, "poe2")).toBe(true);
  });

  it("une même clé quelles que soient les valeurs", () => {
    expect(modKey("Monsters deal 25% of Damage as Extra Fire")).toBe(modKey("Monsters deal 30% of Damage as Extra Fire"));
    expect(modKey("Players have -12% to all  Resistances")).toBe("players have #% to all resistances");
    expect(modKey("+1.5 something")).toBe("# something");
  });

  it("le clic fait tourner la marque puis l'efface", () => {
    expect(nextDecision(null)).toBe("danger");
    expect(nextDecision("danger")).toBe("warning");
    expect(nextDecision("warning")).toBe("desirable");
    expect(nextDecision("desirable")).toBe(null);
    let s = normaliser(null);
    const text = "Area has patches of Ignited Ground";
    s = toggle(s, text);
    expect(decisionOf(s, text)).toBe("danger");
    s = toggle(toggle(toggle(s, text), text), text);
    expect(decisionOf(s, text)).toBe(null);
    expect(Object.keys(s.profiles[0]!)).toHaveLength(0);
  });

  it("chaque profil a ses marques", () => {
    let s = toggle(normaliser(null), "Monsters are Armoured");
    s = { ...s, profile: 1 };
    expect(decisionOf(s, "Monsters are Armoured")).toBe(null);
    s = toggle(toggle(s, "Monsters are Armoured"), "Monsters are Armoured");
    expect(decisionOf(s, "Monsters are Armoured")).toBe("warning");
    expect(decisionOf({ ...s, profile: 0 }, "Monsters are Armoured")).toBe("danger");
  });

  it("bilan et mods contrôlés", () => {
    const mods = [mod("Area has patches of Ignited Ground"), mod("Monsters are Armoured"), mod("rune", "rune")];
    expect(waystoneMods({ mods })).toHaveLength(2);
    const s = toggle(normaliser(null), "Area has patches of Ignited Ground");
    expect(bilan(s, waystoneMods({ mods }))).toEqual({ danger: 1, warning: 0, desirable: 0 });
  });

  it("réglage abîmé : trois profils, profil 0", () => {
    const s = normaliser({ profile: 9, profiles: [] });
    expect(s.profile).toBe(0);
    expect(s.profiles).toHaveLength(3);
  });
});
