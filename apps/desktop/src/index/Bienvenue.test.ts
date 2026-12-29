import { describe, expect, it } from "vitest";
import { etapesBienvenue } from "./Bienvenue";

describe("premier lancement guidé", () => {
  it("liste le journal, le personnage et la ligue, dans cet ordre", () => {
    const e = etapesBienvenue({ journalTrouve: false, personnage: false, ligue: "Standard" });
    expect(e.map((x) => x.id)).toEqual(["journal", "personnage", "ligue"]);
    expect(e.filter((x) => !x.fait).map((x) => x.id)).toEqual(["journal", "personnage"]);
    expect(e[2]?.titre).toContain("Standard");
  });

  it("tout est fait quand le journal est trouvé et le personnage importé", () => {
    const e = etapesBienvenue({ journalTrouve: true, personnage: true, ligue: "Standard" });
    expect(e.every((x) => x.fait)).toBe(true);
  });
});
