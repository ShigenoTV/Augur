import { locale, nt } from "@augur/ui";
import type { LedgerStatus } from "../bridge";
import { formatDuration } from "../index/ledger";

/** Une case du bandeau : libellé discret et valeur. */
export type Segment = { label: string; value: string };

/** Secondes écoulées depuis le début de la session (RFC 3339), à `now` (ms). */
export function elapsedSecs(startedAt: string | null, now: number): number | null {
  if (!startedAt) return null;
  const t = new Date(startedAt).getTime();
  if (Number.isNaN(t)) return null;
  return Math.max(0, Math.floor((now - t) / 1000));
}

/**
 * Contenu du bandeau : durée, maps, puis le rythme en maps par heure. Vide hors session.
 */
export function segments(status: LedgerStatus | null, now: number): Segment[] {
  if (!status?.active) return [];
  const maps = status.summary?.maps.length ?? 0;
  const out: Segment[] = [
    { label: nt("Session"), value: formatDuration(elapsedSecs(status.startedAt, now)) },
    { label: nt("Maps"), value: String(maps) },
  ];
  const rate = status.summary?.mapsParHeure;
  out.push({
    label: nt("Rythme"),
    value:
      rate == null || !Number.isFinite(rate)
        ? "–"
        : `${rate.toLocaleString(locale(), { minimumFractionDigits: 1, maximumFractionDigits: 1 })} maps/h`,
  });
  return out;
}
