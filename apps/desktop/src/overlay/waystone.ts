/**
 * Contrôle des Waystones (PoE 2), comme le « map check » d'Exiled Exchange 2 : chaque mod d'une
 * Waystone copiée est surligné selon la marque choisie par le joueur (à éviter, gênant, voulu).
 * Un clic sur un mod fait tourner sa marque ; elle vaut pour toutes les Waystones suivantes du
 * même profil. Trois profils (par exemple : farm, boss, rapide).
 */
import type { ItemMod, ParsedItem } from "@augur/ui";
import { WAYSTONES_PAR_DEFAUT, type WaystoneDecision, type WaystoneSettings } from "../bridge";

export const WAYSTONE_CLASS = "Waystones";

export function isWaystone(item: Pick<ParsedItem, "itemClass">): boolean {
  return item.itemClass === WAYSTONE_CLASS;
}

/** Clé d'un mod : chiffres remplacés par « # », espaces réduits, minuscules. */
export function modKey(text: string): string {
  return text
    .replace(/[+-]?\d+(?:[.,]\d+)?/g, "#")
    .replace(/\s+/g, " ")
    .trim()
    .toLowerCase();
}

/** Ordre du clic : sans marque → à éviter → gênant → voulu → sans marque. */
const CYCLE: (WaystoneDecision | null)[] = [null, "danger", "warning", "desirable"];

export function nextDecision(d: WaystoneDecision | null): WaystoneDecision | null {
  return CYCLE[(CYCLE.indexOf(d) + 1) % CYCLE.length] ?? null;
}

/** Mods à contrôler : tout sauf les runes. */
export function waystoneMods(item: Pick<ParsedItem, "mods">): ItemMod[] {
  return item.mods.filter((m) => m.kind !== "rune");
}

export function normaliser(s: WaystoneSettings | undefined | null): WaystoneSettings {
  const base = s ?? WAYSTONES_PAR_DEFAUT;
  const profiles = [0, 1, 2].map((i) => ({ ...(base.profiles[i] ?? {}) }));
  const profile = base.profile >= 0 && base.profile < 3 ? base.profile : 0;
  return { profile, profiles };
}

export function decisionOf(s: WaystoneSettings, text: string): WaystoneDecision | null {
  return s.profiles[s.profile]?.[modKey(text)] ?? null;
}

/** Réglage après un clic sur un mod. */
export function toggle(s: WaystoneSettings, text: string): WaystoneSettings {
  const n = normaliser(s);
  const key = modKey(text);
  const rules = { ...n.profiles[n.profile] };
  const next = nextDecision(rules[key] ?? null);
  if (next) rules[key] = next;
  else delete rules[key];
  n.profiles[n.profile] = rules;
  return n;
}

/** Bilan affiché en tête : nombre de mods de chaque marque. */
export function bilan(s: WaystoneSettings, mods: ItemMod[]): Record<WaystoneDecision, number> {
  const out: Record<WaystoneDecision, number> = { danger: 0, warning: 0, desirable: 0 };
  for (const m of mods) {
    const d = decisionOf(s, m.text);
    if (d) out[d]++;
  }
  return out;
}
