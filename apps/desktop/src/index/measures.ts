import { tn } from "@augur/ui";
import type { MeasureCounts } from "../bridge";


/** « 3 objets, 1 code PoB, 2 zones, 0 note » : ce que la session a gardé. */
export function describeCounts(c: MeasureCounts): string {
  return [
    tn(c.items, "{n} objet", "{n} objets"),
    tn(c.pobCodes, "{n} code PoB", "{n} codes PoB"),
    tn(c.zones, "{n} zone", "{n} zones"),
    tn(c.notes, "{n} note", "{n} notes"),
  ].join(", ");
}

/** Heure locale « 15:30 » d'un horodatage RFC 3339. */
export function shortTime(rfc3339: string | null): string {
  if (!rfc3339) return "";
  const d = new Date(rfc3339);
  if (Number.isNaN(d.getTime())) return "";
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
}
