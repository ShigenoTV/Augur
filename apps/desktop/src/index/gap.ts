import { locale, nt, t, tn } from "@augur/ui";
import type { GapItem, GapLever, GapReport, GapResistance } from "../bridge";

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

/** Emplacements dont l'objet de la cible peut être généré par un craft : tout objet non unique. */
export function generationSlots(items: GapItem[]): GapItem[] {
  return sortItems(items).filter((i) => i.target !== null && !i.targetUnique);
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

/** Ligne de la carte des chiffres : DPS, EHP, vie, bouclier ou une résistance. */
export type StatKey = "dps" | "ehp" | "life" | "energyShield" | GapResistance["element"];

/** Ce que le changement fait gagner à la ligne `key` (null : pas calculé). */
export function leverGain(lever: GapLever, key: StatKey): number | null {
  const g = lever.gains;
  switch (key) {
    case "dps":
      return g.dps;
    case "ehp":
      return g.ehp;
    case "life":
      return g.life;
    case "energyShield":
      return g.energyShield;
    default:
      return g.resistances.find((r) => r.element === key)?.value ?? null;
  }
}

/** Les changements qui font monter la ligne `key`, du plus fort au plus faible. */
export function leversFor(levers: GapLever[], key: StatKey, limit = 5): GapLever[] {
  return levers
    .filter((l) => (leverGain(l, key) ?? 0) >= 0.5)
    .sort((a, b) => (leverGain(b, key) ?? 0) - (leverGain(a, key) ?? 0))
    .slice(0, limit);
}

const RESISTANCE: Record<GapResistance["element"], RegExp> = {
  fire: /Fire\b.*Resist|Elemental Resist|all Resist/i,
  cold: /Cold\b.*Resist|Elemental Resist|all Resist/i,
  lightning: /Lightning\b.*Resist|Elemental Resist|all Resist/i,
  chaos: /Chaos\b.*Resist|all Resist/i,
};

/**
 * Mods de l'objet cible à mettre en avant pour la ligne `key` : ceux qui
 * parlent de la stat (vie, bouclier, résistance) ; pour le DPS et l'EHP, les
 * premiers mods qui manquent.
 */
export function modsFor(mods: string[], key: StatKey, limit = 4): string[] {
  const filtre =
    key === "life"
      ? /maximum Life|increased Life/i
      : key === "energyShield"
        ? /Energy Shield/i
        : key === "dps" || key === "ehp"
          ? null
          : RESISTANCE[key];
  return (filtre ? mods.filter((m) => filtre.test(m)) : mods).slice(0, limit);
}

/** Gain lisible : « +412 (+59 %) » pour un chiffre, « +30 » pour une résistance. */
export function formatLeverGain(key: StatKey, gain: number, current: number | null): string {
  if (key !== "dps" && key !== "ehp" && key !== "life" && key !== "energyShield") {
    return `+${Math.round(gain).toLocaleString(locale())}`;
  }
  const abs = `+${formatStat(gain)}`;
  if (current === null || current <= 0) return abs;
  return `${abs} (${formatGain((gain / current) * 100)})`;
}
