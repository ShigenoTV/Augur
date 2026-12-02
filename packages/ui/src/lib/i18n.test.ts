import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, resolve } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { formatAge, formatNumber, formatSignedPercent } from "./format";
import { getLangue, setLangue, t, tn } from "./i18n";
import { EN } from "./i18n-en";

afterEach(() => setLangue("fr"));

/** Sources de l'interface : composants partagés et application de bureau. */
const RACINES = [resolve(__dirname, ".."), resolve(__dirname, "../../../../apps/desktop/src")];

function fichiers(dossier: string): string[] {
  return readdirSync(dossier).flatMap((nom) => {
    const chemin = join(dossier, nom);
    if (statSync(chemin).isDirectory()) return fichiers(chemin);
    if (!/\.tsx?$/.test(nom) || /\.test\.tsx?$/.test(nom) || nom === "i18n-en.ts") return [];
    return [chemin];
  });
}

/** Chaîne JS entre guillemets doubles → texte. */
function lire(brut: string): string {
  return JSON.parse(`"${brut.replace(/\\'/g, "'")}"`) as string;
}

const LITTERAL = String.raw`"((?:[^"\\]|\\.)*)"`;

/** Toutes les phrases passées à t(), nt() et tn() dans le code. */
function phrases(): { texte: string; fichier: string }[] {
  const out: { texte: string; fichier: string }[] = [];
  for (const racine of RACINES) {
    for (const f of fichiers(racine)) {
      const src = readFileSync(f, "utf8");
      for (const m of src.matchAll(new RegExp(String.raw`\b(?:t|nt)\(\s*` + LITTERAL, "g"))) {
        out.push({ texte: lire(m[1]!), fichier: f });
      }
      for (const m of src.matchAll(new RegExp(String.raw`\btn\([^,]+,\s*` + LITTERAL + String.raw`,\s*` + LITTERAL, "g"))) {
        out.push({ texte: lire(m[1]!), fichier: f }, { texte: lire(m[2]!), fichier: f });
      }
    }
  }
  return out;
}

const variables = (s: string) => [...s.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();

describe("langue de l'interface", () => {
  it("chaque texte de l'interface a sa traduction anglaise", () => {
    const toutes = phrases();
    expect(toutes.length).toBeGreaterThan(500);
    const manquantes = [...new Set(toutes.filter((p) => !(p.texte in EN)).map((p) => `${p.texte}  (${p.fichier})`))];
    expect(manquantes).toEqual([]);
  });

  it("les {variables} de chaque traduction sont celles du français", () => {
    const fausses = Object.entries(EN)
      .filter(([fr, en]) => variables(fr).join() !== variables(en).join())
      .map(([fr]) => fr);
    expect(fausses).toEqual([]);
  });

  it("français par défaut : le texte est rendu tel quel", () => {
    expect(getLangue()).toBe("fr");
    expect(t("Réglages")).toBe("Réglages");
    expect(t("Données du jeu : {version}", { version: "4.4" })).toBe("Données du jeu : 4.4");
  });

  it("anglais : texte traduit, variables remplacées, texte inconnu laissé tel quel", () => {
    setLangue("en");
    expect(t("Réglages")).toBe("Settings");
    expect(t("Données du jeu : {version}", { version: "4.4" })).toBe("Game data: 4.4");
    expect(t("+15% to Fire Resistance")).toBe("+15% to Fire Resistance");
  });

  it("pluriels : 0 est singulier en français, pluriel en anglais", () => {
    expect(tn(0, "{n} essai", "{n} essais")).toBe("0 essai");
    expect(tn(2, "{n} essai", "{n} essais")).toBe("2 essais");
    setLangue("en");
    expect(tn(0, "{n} essai", "{n} essais")).toBe("0 tries");
    expect(tn(1, "{n} essai", "{n} essais")).toBe("1 try");
  });

  it("nombres et durées suivent la langue", () => {
    expect(formatNumber(1234)).toBe("1 234");
    setLangue("en");
    expect(formatNumber(1234)).toBe("1,234");
    expect(formatSignedPercent(0.124)).toBe("+12.4%");
    expect(formatAge("2026-01-01T10:00:00Z", new Date("2026-01-01T10:05:00Z"))).toBe("5 min ago");
  });
});
