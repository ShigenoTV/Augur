import type { ItemMod } from "../types";

/**
 * « +#% total Resistance » d'un objet, comme la pseudo-stat du site de trade :
 * somme des résistances au feu, au froid, à la foudre et au chaos de tous ses
 * mods (implicites, runes et explicites). « all Elemental Resistances » compte
 * trois fois, « Fire and Cold Resistances » deux fois. Les réductions
 * (« -10% to … ») se retranchent. `null` : aucun mod de résistance.
 */
export function totalResistance(mods: ItemMod[]): number | null {
  let total = 0;
  let trouve = false;
  for (const m of mods) {
    // Ctrl+Alt+C : « +35(30-35)% » et « — Unscalable Value » retirés.
    const texte = m.text
      .replace(/\(\s*-?\d+(?:\.\d+)?\s*-\s*-?\d+(?:\.\d+)?\s*\)/g, "")
      .replace(/\s*—.*$/, "")
      .trim();
    const r = /^([+-]?\d+(?:\.\d+)?)% to (.+?) Resistances?$/i.exec(texte);
    if (!r) continue;
    const valeur = Number(r[1]);
    const cible = r[2]!.toLowerCase();
    let n: number;
    if (cible === "all elemental") n = 3;
    else if (cible.startsWith("maximum")) continue;
    else {
      n = ["fire", "cold", "lightning", "chaos"].filter((e) => new RegExp(`\\b${e}\\b`).test(cible)).length;
    }
    if (n === 0) continue;
    total += valeur * n;
    trouve = true;
  }
  return trouve ? total : null;
}
