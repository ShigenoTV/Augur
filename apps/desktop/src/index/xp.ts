import { nt } from "@augur/ui";
import type { XpStatus } from "../bridge";

/** Couleur du multiplicateur : plein, entamé, fortement réduit. */
export function xpCouleur(m: number | null): string {
  if (m === null) return "text-text-subtle";
  if (m >= 100) return "text-signal-gain";
  if (m >= 70) return "text-signal-warn";
  return "text-signal-loss";
}

/** Conseil selon la marge (zone sûre restante). */
export function xpMarge(xp: XpStatus | null): string {
  if (!xp || xp.marge === null || xp.multiplicateur === null) return nt("Niveaux inconnus : entre dans une zone ou règle ton niveau.");
  if (xp.multiplicateur < 100 && xp.marge < 0) return nt("Zone trop haute : l'XP est réduite.");
  if (xp.multiplicateur < 100) return nt("Zone trop basse : l'XP est réduite.");
  if (xp.marge <= 1) return nt("Idéal : le plus d'XP par monstre, sans pénalité.");
  return nt("Pas de pénalité. Une zone plus haute donnerait plus d'XP par monstre.");
}

/** Case « XP » du bandeau Ledger, ou null si le multiplicateur est inconnu. */
export function xpSegment(xp: XpStatus | null): { label: string; value: string } | null {
  if (!xp || xp.multiplicateur === null) return null;
  return { label: nt("XP"), value: `${xp.multiplicateur} %` };
}
