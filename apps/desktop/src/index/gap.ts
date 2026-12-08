import { locale, nt, t, tn } from "@augur/ui";
import type { GapItem, GapReport } from "../bridge";

/** Libellés français des emplacements de Path of Building (« Helmet » → « Casque »). */
const SLOTS: Record<string, string> = {
  "Weapon 1": nt("Arme"),
  "Weapon 2": nt("Main gauche"),
  Helmet: nt("Casque"),
  "Body Armour": nt("Armure"),
  Gloves: nt("Gants"),
  Boots: nt("Bottes"),
  Amulet: nt("Amulette"),
  "Ring 1": nt("Anneau gauche"),
  "Ring 2": nt("Anneau droit"),
  "Ring 3": nt("Troisième anneau"),
  Belt: nt("Ceinture"),
};

export function pobSlotLabel(slot: string): string {
  if (SLOTS[slot]) return t(SLOTS[slot]);
  const flacon = /^Flask (\d+)$/.exec(slot);
  if (flacon) return t("Flacon {n}", { n: flacon[1] ?? "" });
  const charme = /^Charm (\d+)$/.exec(slot);
  if (charme) return t("Charme {n}", { n: charme[1] ?? "" });
  if (slot.startsWith("Jewel")) return t("Joyau");
  return slot;
}

/** 12 345 ; 1,2 M au-delà du million ; « — » si inconnu. */
export function formatStat(v: number | null): string {
  if (v === null || !Number.isFinite(v)) return "—";
  if (Math.abs(v) >= 1_000_000) {
    return `${(v / 1_000_000).toLocaleString(locale(), { maximumFractionDigits: 1 })} M`;
  }
  return Math.round(v).toLocaleString(locale());
}

/** Écart en % de la cible par rapport à l'actuel (« +35 % »), ou null. */
export function percentGap(current: number | null, target: number | null): string | null {
  if (current === null || target === null || current <= 0) return null;
  const p = Math.round(((target - current) / current) * 100);
  if (p === 0) return "=";
  return `${p > 0 ? "+" : "−"}${Math.abs(p)} %`;
}

/** Ce qu'il reste à faire sur un emplacement, en une ligne. */
export function itemSummary(item: GapItem): string {
  switch (item.status) {
    case "reached":
      return t("Atteint");
    case "otherItem":
      return t("Unique à obtenir : {nom}", { nom: item.target ?? "?" });
    case "empty":
      return item.targetUnique ? t("Rien d'équipé, unique à obtenir : {nom}", { nom: item.target ?? "?" }) : t("Rien d'équipé");
    case "improve": {
      const parts: string[] = [];
      if (item.missingMods.length > 0) parts.push(tn(item.missingMods.length, "{n} mod manquant", "{n} mods manquants"));
      if (item.weakerMods.length > 0) parts.push(tn(item.weakerMods.length, "{n} plus faible", "{n} plus faibles"));
      return parts.join(", ");
    }
  }
}

/** Emplacements atteints sur le total, pour le titre de la liste. */
export function progress(report: GapReport): { reached: number; total: number } {
  return { reached: report.items.filter((i) => i.status === "reached").length, total: report.items.length };
}

/** Les emplacements à travailler d'abord : vides, autre unique, puis le plus de mods manquants. */
export function sortItems(items: GapItem[]): GapItem[] {
  const rank = (i: GapItem) => (i.status === "empty" ? 0 : i.status === "otherItem" ? 1 : i.status === "improve" ? 2 : 3);
  return items
    .map((item, index) => ({ item, index }))
    .sort(
      (a, b) =>
        rank(a.item) - rank(b.item) ||
        b.item.missingMods.length - a.item.missingMods.length ||
        b.item.weakerMods.length - a.item.weakerMods.length ||
        a.index - b.index,
    )
    .map((x) => x.item);
}

/**
 * Emplacements où un craft peut rapprocher l'objet porté de la cible : un
 * objet est équipé, la cible porte un objet non unique, et des mods manquent
 * ou sont plus faibles. Dans l'ordre de la liste de l'écart.
 */
export function craftSlots(items: GapItem[]): GapItem[] {
  return sortItems(items).filter(
    (i) => i.status === "improve" && !i.targetUnique && i.current !== null && i.missingMods.length + i.weakerMods.length > 0,
  );
}

/** Gain en % lisible : « +4,5 % », « +0,1 % », « = » sous 0,05 %. */
export function formatGain(p: number | null): string {
  if (p === null || !Number.isFinite(p)) return "—";
  if (Math.abs(p) < 0.05) return "=";
  const dec = Math.abs(p) < 10 ? 1 : 0;
  const v = Math.abs(p).toLocaleString(locale(), { maximumFractionDigits: dec, minimumFractionDigits: dec });
  return `${p > 0 ? "+" : "−"}${v} %`;
}

/** Budget saisi (« 50 », « 12,5 ») ; null s'il n'est pas un nombre positif. */
export function readBudget(v: string): number | null {
  const n = Number(v.trim().replace(",", "."));
  return Number.isFinite(n) && n > 0 ? n : null;
}
