import type { TradeMod, TradeModChoice } from "../bridge";

/** Pas des boutons − / + d'une valeur de mod : environ 5 % de la valeur, au moins 1 (0,1 sous 2). */
export function modStep(value: number): number {
  const v = Math.abs(value);
  if (v < 2) return 0.1;
  if (v < 20) return 1;
  return Math.max(1, Math.round(v * 0.05));
}

/** Valeur après un appui sur − (sens -1) ou + (sens 1), jamais sous 0, arrondie au pas. */
export function stepValue(value: number, sens: 1 | -1): number {
  const pas = modStep(value);
  const v = Math.max(0, value + sens * pas);
  return pas < 1 ? Math.round(v * 10) / 10 : Math.round(v);
}

/** Choix envoyés pour relancer la cote, dans l'ordre des mods. */
export function choices(mods: TradeMod[]): TradeModChoice[] {
  return mods.map((m) => ({ enabled: m.searchable && m.enabled, value: m.value }));
}

/** Mods cochés, sur ceux que le trade sait chercher. */
export function countEnabled(mods: TradeMod[]): { enabled: number; searchable: number } {
  return {
    enabled: mods.filter((m) => m.searchable && m.enabled).length,
    searchable: mods.filter((m) => m.searchable).length,
  };
}

/** Valeur à l'affichage : entière si elle l'est, sinon une ou deux décimales. */
export function formatValue(v: number): string {
  return Number.isInteger(v) ? String(v) : String(Math.round(v * 100) / 100);
}
