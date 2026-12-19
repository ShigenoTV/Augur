/** Cours des devises dans la calculatrice : unités proposées, devises en tête, conversions. */
import { nt } from "@augur/ui";
import type { CalculatorRate, CalculatorRates } from "../bridge";

export type Unite = { id: string; court: string; nom: string };

const UNITES: Record<"poe1" | "poe2", Unite[]> = {
  poe2: [
    { id: "exalted", court: "ex", nom: nt("Exalted") },
    { id: "divine", court: "div", nom: nt("Divine") },
    { id: "chaos", court: "c", nom: nt("Chaos") },
  ],
  poe1: [
    { id: "chaos", court: "c", nom: nt("Chaos") },
    { id: "divine", court: "div", nom: nt("Divine") },
  ],
};

/** Devises affichées d'office, dans cet ordre (les autres sous « toutes les devises »). */
const FAVORIS: Record<"poe1" | "poe2", string[]> = {
  poe2: ["divine", "exalted", "chaos", "annul", "alch", "regal", "vaal", "fracturing-orb"],
  poe1: ["divine", "exalted", "chaos", "mirror", "annul", "alch", "vaal", "fusing"],
};

export function unites(game: "poe1" | "poe2"): Unite[] {
  return UNITES[game];
}

export function favoris(c: CalculatorRates): CalculatorRate[] {
  const ordre = FAVORIS[c.game];
  return ordre.flatMap((id) => c.rates.filter((r) => r.id === id));
}

/** Valeur de 1 `id` en `unite` (`null` si l'une des deux n'est pas cotée). */
export function valeurEn(c: CalculatorRates, id: string, unite: string): number | null {
  const v = c.rates.find((r) => r.id === id)?.value;
  const u = unite === c.base ? 1 : c.rates.find((r) => r.id === unite)?.value;
  if (!v || !u) return null;
  return v / u;
}

/** Cours d'exemple, hors Tauri (aperçu dans le navigateur, captures). */
export const APERCU: CalculatorRates = {
  game: "poe2",
  league: "Standard",
  base: "exalted",
  rates: [
    { id: "divine", name: "Divine Orb", value: 512 },
    { id: "fracturing-orb", name: "Fracturing Orb", value: 98 },
    { id: "annul", name: "Orb of Annulment", value: 41 },
    { id: "chaos", name: "Chaos Orb", value: 7.23 },
    { id: "vaal", name: "Vaal Orb", value: 3.27 },
    { id: "exalted", name: "Exalted Orb", value: 1 },
    { id: "regal", name: "Regal Orb", value: 0.42 },
    { id: "alch", name: "Orb of Alchemy", value: 0.35 },
  ],
};
