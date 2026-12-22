import type { Element, ItemDelta } from "@augur/ui";

/**
 * Comparaison de deux objets copiés (Ctrl+C) : chacun a été évalué contre l'objet
 * porté dans le même emplacement, avec le même build. Leurs valeurs « après »
 * (DPS, EHP, résistances) sont donc directement comparables entre elles.
 */
export type CompareEntry = {
  /** Texte copié : le même objet recopié n'est pas comparé à lui-même. */
  key: string;
  name: string;
  game: "poe1" | "poe2";
  delta: ItemDelta;
};

export type CompareRow = {
  /** « dps », « ehp » ou un élément de résistance. */
  stat: "dps" | "ehp" | Element;
  reference: number;
  current: number;
  /** Résistance : plafond du personnage. */
  cap?: number;
};

/** Les deux anneaux se valent : un anneau se compare à un autre, quel que soit le doigt retenu. */
export function slotFamily(slot: string): string {
  return /^ring\d$/.test(slot) ? "ring" : slot;
}

/** Même valeur à l'arrondi près (calculs refaits par PoB à chaque objet). */
function proche(a: number, b: number): boolean {
  return Math.abs(a - b) <= Math.max(0.5, Math.abs(a) * 1e-4);
}

/**
 * Les deux objets se comparent-ils ? Même jeu, même emplacement, même compétence,
 * et le même build de départ (sinon le personnage a été réimporté entre les deux).
 */
export function comparable(a: CompareEntry, b: CompareEntry): boolean {
  if (a.key === b.key || a.game !== b.game) return false;
  const da = a.delta;
  const db = b.delta;
  if (da.support === "unsupported" || db.support === "unsupported") return false;
  if (slotFamily(da.slot) !== slotFamily(db.slot)) return false;
  if ((da.skill ?? null) !== (db.skill ?? null)) return false;
  return proche(da.dps.before, db.dps.before) && proche(da.ehp.before, db.ehp.before);
}

const ELEMENTS: Element[] = ["fire", "cold", "lightning", "chaos"];

/**
 * Lignes de la comparaison : DPS et EHP, puis les résistances qui diffèrent entre
 * les deux objets. Une résistance absente d'un delta n'a pas bougé : sa valeur est
 * celle du build de départ, lue dans l'autre delta.
 */
export function compareRows(reference: ItemDelta, current: ItemDelta): CompareRow[] {
  const rows: CompareRow[] = [
    { stat: "dps", reference: reference.dps.after, current: current.dps.after },
    { stat: "ehp", reference: reference.ehp.after, current: current.ehp.after },
  ];
  for (const element of ELEMENTS) {
    const r = reference.resistances.find((x) => x.element === element);
    const c = current.resistances.find((x) => x.element === element);
    if (!r && !c) continue;
    const ref = r ? r.after : c!.before;
    const cur = c ? c.after : r!.before;
    if (Math.abs(ref - cur) < 0.5) continue;
    rows.push({ stat: element, reference: ref, current: cur, cap: (c ?? r)!.cap });
  }
  return rows;
}

/** L'objet copié fait-il mieux que la référence sur cette ligne ? `null` : égalité. */
export function rowBetter(row: CompareRow): boolean | null {
  const d = row.current - row.reference;
  const seuil = row.stat === "dps" || row.stat === "ehp" ? Math.max(0.5, Math.abs(row.reference) * 1e-3) : 0.5;
  if (Math.abs(d) < seuil) return null;
  // Une résistance déjà au plafond ne gagne plus rien au-delà.
  if (row.cap !== undefined && Math.min(row.current, row.cap) === Math.min(row.reference, row.cap)) return null;
  return d > 0;
}

/**
 * Ce que l'overlay compare après un nouvel objet évalué : la référence fixée par le
 * joueur, sinon l'objet copié juste avant. Renvoie aussi le nouvel « objet précédent ».
 */
export function nextComparison(
  current: CompareEntry,
  previous: CompareEntry | null,
  locked: CompareEntry | null,
): { reference: CompareEntry | null; previous: CompareEntry } {
  const ref = locked ?? previous;
  return { reference: ref && comparable(ref, current) ? ref : null, previous: current };
}
