import { t, tn } from "@augur/ui";
import type { TargetProgress } from "../bridge";
import { pobSlotLabel } from "../index/gap";

/** Ligne « vers la cible » de l'overlay, et si l'objet copié rapproche de la cible. */
export function targetLine(p: TargetProgress): { text: string; better: boolean | null } {
  const slot = pobSlotLabel(p.slot).toLowerCase();
  if (p.targetUnique) {
    if (p.status === "reached") return { text: t("C'est l'unique de ta cible ({slot}) : {nom}", { slot, nom: p.target ?? "?" }), better: true };
    return { text: t("Ta cible porte {nom} ({slot})", { nom: p.target ?? t("un unique"), slot }), better: null };
  }
  const base = tn(p.reached, "Vers la cible ({slot}) : {n} mod sur {total}", "Vers la cible ({slot}) : {n} mods sur {total}", { slot, total: p.total });
  if (p.currentReached === null) return { text: base, better: null };
  const better = p.reached === p.currentReached ? null : p.reached > p.currentReached;
  return { text: `${base} · ${t("ton objet : {n} sur {total}", { n: p.currentReached, total: p.total })}`, better };
}

/** Mods de la cible qui manquent encore à l'objet copié, en lignes courtes. */
export function targetMissing(p: TargetProgress, max = 3): string[] {
  const lines = [
    ...p.missingMods.map((m) => t("manque {mod}", { mod: m })),
    ...p.weakerMods.map((m) => t("faible : {actuel} (cible {cible})", { actuel: m.current, cible: m.target })),
  ];
  return lines.length > max ? [...lines.slice(0, max), tn(lines.length - max, "… et {n} autre", "… et {n} autres")] : lines;
}
