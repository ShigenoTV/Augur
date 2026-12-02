import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { EN } from "../../../../packages/ui/src/lib/i18n-en";
import { describe, expect, it } from "vitest";
import { champManquant, diagnosticTicket, ideeManquante, LIGNES_JOURNAL_TICKET, messageTicket, MODULES_BUG, MODULES_IDEE } from "./bugReport";

describe("signaler un bug", () => {
  it("joint les dernières lignes du journal", () => {
    const journal = Array.from({ length: 40 }, (_, i) => `ligne ${i}`);
    const t = diagnosticTicket("Augur : v0.1.16", journal);
    expect(t.startsWith("Augur : v0.1.16\n\nJournal")).toBe(true);
    expect(t).toContain("ligne 39");
    expect(t).not.toContain(`ligne ${39 - LIGNES_JOURNAL_TICKET}\n`);
    expect(diagnosticTicket("résumé", [])).toBe("résumé");
  });

  it("exige titre, étapes et résultat", () => {
    expect(champManquant({ titre: " ", etapes: "a", attendu: "b" })).toMatch(/titre/);
    expect(champManquant({ titre: "x", etapes: "", attendu: "b" })).toMatch(/fait/);
    expect(champManquant({ titre: "x", etapes: "a", attendu: "" })).toMatch(/passé/);
    expect(champManquant({ titre: "x", etapes: "a", attendu: "b" })).toBeNull();
  });

  it("propose les mêmes options que le modèle de ticket GitHub", () => {
    const yml = readFileSync(resolve(process.cwd(), "../../.github/ISSUE_TEMPLATE/bug-beta.yml"), "utf8");
    for (const m of MODULES_BUG) expect(yml).toContain(`        - ${m}\n`);
  });

  it.each(["bug-beta.yml", "idee.yml", "bug-en.yml", "idea-en.yml"])("garde le modèle %s valide (sinon GitHub ouvre un ticket vierge)", (fichier) => {
    const yml = readFileSync(resolve(process.cwd(), `../../.github/ISSUE_TEMPLATE/${fichier}`), "utf8");
    // Une valeur YAML sans guillemets ne peut pas contenir « : » suivi d'un espace.
    const fautives = yml
      .split("\n")
      .map((l) => /^\s*(?:- )?[\w-]+: (.*)$/.exec(l)?.[1]?.trim() ?? "")
      .filter((v) => v && !/^["'|>[{]/.test(v) && /:\s/.test(v));
    expect(fautives).toEqual([]);
  });

  it("propose les mêmes options que le modèle d'idée GitHub", () => {
    const yml = readFileSync(resolve(process.cwd(), "../../.github/ISSUE_TEMPLATE/idee.yml"), "utf8");
    for (const m of MODULES_IDEE) expect(yml).toContain(`        - ${m}\n`);
    expect(yml).toContain('labels: ["enhancement"]');
    expect(yml).not.toMatch(/labels:.*bug/);
  });

  it("modèles anglais : options traduites, mêmes champs et mêmes étiquettes", () => {
    const lire = (f: string) => readFileSync(resolve(process.cwd(), `../../.github/ISSUE_TEMPLATE/${f}`), "utf8");
    const ids = (y: string) => [...y.matchAll(/^    id: (\w+)\r?$/gm)].map((m) => m[1]);
    const labels = (y: string) => /^labels: .*$/m.exec(y)?.[0];
    for (const [fr, en, modules] of [
      ["bug-beta.yml", "bug-en.yml", MODULES_BUG],
      ["idee.yml", "idea-en.yml", MODULES_IDEE],
    ] as const) {
      const yfr = lire(fr);
      const yen = lire(en);
      for (const m of modules) expect(yen).toContain(`        - ${EN[m]}\n`);
      expect(ids(yen)).toEqual(ids(yfr));
      expect(labels(yen)).toBe(labels(yfr));
    }
  });

  it("exige titre et idée", () => {
    expect(ideeManquante({ titre: " ", idee: "a" })).toMatch(/titre/);
    expect(ideeManquante({ titre: "x", idee: "" })).toMatch(/idée/);
    expect(ideeManquante({ titre: "x", idee: "a" })).toBeNull();
  });

  it("signale le rapport complet copié dans le presse-papiers", () => {
    expect(messageTicket({ truncated: false, copied: true })).toMatch(/presse-papiers.*Ctrl\+V/);
    expect(messageTicket({ truncated: true, copied: true })).toMatch(/raccourci.*presse-papiers/);
    expect(messageTicket({ truncated: true, copied: false })).not.toMatch(/presse-papiers/);
  });
});
