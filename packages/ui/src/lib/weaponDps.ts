/**
 * DPS d'une arme lu dans son texte copié (Ctrl+C), comme la ligne
 * « DPS / Physical DPS / Elemental DPS » des outils de trade : dégâts moyens
 * de chaque ligne « … Damage: min-max » multipliés par « Attacks per Second ».
 * Les valeurs copiées sont celles de l'objet, qualité et mods locaux compris.
 */
export interface WeaponDps {
  total: number;
  physical: number;
  elemental: number;
  chaos: number;
}

const ELEMENTS = new Set(["fire", "cold", "lightning", "elemental"]);

/** Moyenne cumulée des fourchettes « 10-20, 3-8 (augmented) ». */
function moyenne(valeurs: string): number {
  let somme = 0;
  for (const m of valeurs.matchAll(/(\d+(?:\.\d+)?)\s*-\s*(\d+(?:\.\d+)?)/g)) {
    somme += (Number(m[1]) + Number(m[2])) / 2;
  }
  return somme;
}

/** `null` : pas une arme (pas de cadence d'attaque ou aucun dégât). */
export function weaponDps(rawText: string): WeaponDps | null {
  let aps: number | null = null;
  let physical = 0;
  let elemental = 0;
  let chaos = 0;
  for (const brute of rawText.split(/\r?\n/)) {
    const ligne = brute.trim();
    const cadence = /^Attacks per Second:\s*(\d+(?:\.\d+)?)/.exec(ligne);
    if (cadence) {
      aps = Number(cadence[1]);
      continue;
    }
    const degats = /^(Physical|Fire|Cold|Lightning|Elemental|Chaos) Damage:\s*(.+)$/.exec(ligne);
    if (!degats) continue;
    const genre = degats[1]!.toLowerCase();
    const v = moyenne(degats[2]!);
    if (genre === "physical") physical += v;
    else if (ELEMENTS.has(genre)) elemental += v;
    else chaos += v;
  }
  if (aps === null || !(aps > 0)) return null;
  const total = physical + elemental + chaos;
  if (total <= 0) return null;
  return { total: total * aps, physical: physical * aps, elemental: elemental * aps, chaos: chaos * aps };
}
