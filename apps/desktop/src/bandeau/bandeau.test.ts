import { describe, expect, it } from "vitest";
import type { LedgerStatus } from "../bridge";
import { elapsedSecs, segments } from "./bandeau";

const base: LedgerStatus = {
  active: true,
  startedAt: "2026-11-19T20:00:00Z",
  strategy: { waystoneTier: null, tablets: [], mechanics: [], note: "" },
  summary: null,
  lastSavedId: null,
  storageError: null,
};
const t = (iso: string) => new Date(iso).getTime();

describe("bandeau Ledger", () => {
  it("compte la durée depuis le début de la session", () => {
    expect(elapsedSecs("2026-11-19T20:00:00Z", t("2026-11-19T21:02:30Z"))).toBe(3750);
    expect(elapsedSecs(null, 0)).toBeNull();
    expect(elapsedSecs("pas une date", 0)).toBeNull();
    // Horloge en retard sur le début : jamais de durée négative.
    expect(elapsedSecs("2026-11-19T20:00:00Z", t("2026-11-19T19:59:00Z"))).toBe(0);
  });

  it("vide hors session", () => {
    expect(segments(null, 0)).toEqual([]);
    expect(segments({ ...base, active: false }, 0)).toEqual([]);
  });

  it("durée, maps et rythme", () => {
    const s = segments(
      { ...base, summary: { maps: [{}, {}, {}], mapsParHeure: 6.4 } as unknown as LedgerStatus["summary"] },
      t("2026-11-19T20:30:05Z"),
    );
    expect(s.map((x) => x.value)).toEqual(["30 min 05", "3", "6,4 maps/h"]);
  });
});
