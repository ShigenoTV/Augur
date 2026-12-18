/** Éditeur de la cote (Ctrl+D) : runes ajoutées et qualité, comme Exiled Exchange 2. */
import { EDITION_AUGMENTS_MAX, EDITION_QUALITE_MAX, type Augment, type Edition } from "../bridge";

export function ajouter(e: Edition, nom: string): Edition {
  if (e.augments.length >= EDITION_AUGMENTS_MAX) return e;
  return { ...e, augments: [...e.augments, nom] };
}

export function retirer(e: Edition, i: number): Edition {
  return { ...e, augments: e.augments.filter((_, j) => j !== i) };
}

/** Qualité après − / + (pas de 1, bornée de 0 à 20) ; `actuelle` : celle de l'objet copié. */
export function qualiteSuivante(e: Edition, actuelle: number, sens: 1 | -1): Edition {
  const q = Math.min(EDITION_QUALITE_MAX, Math.max(0, (e.qualite ?? actuelle) + sens));
  return { ...e, qualite: q === actuelle ? null : q };
}

export function estVide(e: Edition): boolean {
  return e.augments.length === 0 && e.qualite === null;
}

/** Objets à sertir regroupés par genre (Rune, Soul Core, Idol…), dans l'ordre reçu. */
export function parGenre(augments: Augment[]): [string, Augment[]][] {
  const groupes = new Map<string, Augment[]>();
  for (const a of augments) groupes.set(a.genre, [...(groupes.get(a.genre) ?? []), a]);
  return [...groupes.entries()];
}
