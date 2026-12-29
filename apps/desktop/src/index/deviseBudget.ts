/**
 * Monnaie dans laquelle le joueur saisit ses budgets (plan du build, craft proposé, craft généré,
 * répartition, overlay, « Avec mon budget » de la Forge). PoE 2 : Exalted, Chaos ou Divine ;
 * PoE 1 : Chaos ou Divine. Les calculs restent dans la monnaie du jeu (Exalted en PoE 2, Chaos en
 * PoE 1) : le montant saisi y est ramené au cours du marché (table de prix de la Forge, partagée
 * avec l'affichage des coûts).
 *
 * Le choix est gardé par jeu dans le stockage local de la WebView, commun à la fenêtre principale
 * et à l'overlay ; tous les champs budget d'un jeu suivent le même choix.
 */
import { useEffect, useState } from "react";
import type { Affichage } from "./devise";
import type { AffichagePoe1 } from "./devisePoe1";

export type JeuBudget = "poe1" | "poe2";
export type DeviseBudget = "exalt" | "chaos" | "divine";

const CLE: Record<JeuBudget, string> = { poe1: "augur.deviseBudgetPoe1", poe2: "augur.deviseBudgetPoe2" };
/** Événement interne : les autres champs de la même fenêtre suivent le nouveau choix. */
const EVENEMENT = "augur:devise-budget";

/** Monnaies proposées par jeu, la première étant celle des calculs. */
export const DEVISES_BUDGET: Record<JeuBudget, { id: DeviseBudget; court: string; nom: string }[]> = {
  poe2: [
    { id: "exalt", court: "ex", nom: "exalts" },
    { id: "chaos", court: "c", nom: "chaos" },
    { id: "divine", court: "div", nom: "divines" },
  ],
  poe1: [
    { id: "chaos", court: "c", nom: "chaos" },
    { id: "divine", court: "div", nom: "divines" },
  ],
};

/** Cours des monnaies du jeu, en unités de la monnaie des calculs (0 : inconnu). */
export type CoursBudget = Partial<Record<DeviseBudget, number>>;

/** Cours PoE 2 (en Exalted) tirés de l'affichage des coûts. */
export function coursPoe2(a: Affichage): CoursBudget {
  return { exalt: 1, chaos: a.taux.chaos, divine: a.taux.divine };
}

/** Cours PoE 1 (en Chaos) tirés de l'affichage des coûts. */
export function coursPoe1(a: AffichagePoe1): CoursBudget {
  return { chaos: 1, divine: a.divine };
}

/** Monnaie des calculs du jeu (Exalted en PoE 2, Chaos en PoE 1). */
export const deviseCalcul = (jeu: JeuBudget): DeviseBudget => (jeu === "poe1" ? "chaos" : "exalt");
const base = deviseCalcul;

/** La monnaie a-t-elle un cours connu ? (la monnaie des calculs en a toujours un) */
export function disponible(jeu: JeuBudget, devise: DeviseBudget, cours: CoursBudget): boolean {
  if (devise === base(jeu)) return true;
  const c = cours[devise];
  return c !== undefined && Number.isFinite(c) && c > 0;
}

/** Monnaie réellement utilisée : celle choisie si elle a un cours, sinon celle des calculs. */
export function deviseEffective(jeu: JeuBudget, choisie: DeviseBudget, cours: CoursBudget): DeviseBudget {
  const ok = DEVISES_BUDGET[jeu].some((d) => d.id === choisie) && disponible(jeu, choisie, cours);
  return ok ? choisie : base(jeu);
}

/** Montant saisi dans `devise`, ramené dans la monnaie des calculs (null : saisie invalide). */
export function versCalcul(saisi: number | null, jeu: JeuBudget, devise: DeviseBudget, cours: CoursBudget): number | null {
  if (saisi === null || !Number.isFinite(saisi) || saisi <= 0) return null;
  const d = deviseEffective(jeu, devise, cours);
  return d === base(jeu) ? saisi : saisi * (cours[d] as number);
}

/** Nom court d'une monnaie (« ex », « c », « div »). */
export function courtDevise(jeu: JeuBudget, devise: DeviseBudget): string {
  return DEVISES_BUDGET[jeu].find((d) => d.id === devise)?.court ?? (jeu === "poe1" ? "c" : "ex");
}

/** Relit un choix enregistré ; tout ce qui est abîmé retombe sur `defaut`. */
export function lireDeviseBudget(jeu: JeuBudget, brut: string | null, defaut: DeviseBudget = base(jeu)): DeviseBudget {
  return DEVISES_BUDGET[jeu].some((d) => d.id === brut) ? (brut as DeviseBudget) : defaut;
}

function charger(jeu: JeuBudget, defaut: DeviseBudget): DeviseBudget {
  try {
    return lireDeviseBudget(jeu, localStorage.getItem(CLE[jeu]), defaut);
  } catch {
    return defaut;
  }
}

/**
 * Monnaie de saisie des budgets du jeu, gardée et partagée par tous les champs budget.
 * `defaut` : choix tant que le joueur n'en a fait aucun (PoE 1 : la monnaie d'affichage des coûts,
 * comme avant ce réglage).
 */
export function useDeviseBudget(jeu: JeuBudget, defaut: DeviseBudget = base(jeu)) {
  const [devise, setDevise] = useState<DeviseBudget>(() => charger(jeu, defaut));
  useEffect(() => {
    setDevise(charger(jeu, defaut));
    const sync = (e: StorageEvent) => {
      if (e.key === CLE[jeu]) setDevise(lireDeviseBudget(jeu, e.newValue, defaut));
    };
    const interne = (e: Event) => {
      const d = (e as CustomEvent<{ jeu: JeuBudget; devise: DeviseBudget }>).detail;
      if (d?.jeu === jeu) setDevise(d.devise);
    };
    window.addEventListener("storage", sync);
    window.addEventListener(EVENEMENT, interne);
    return () => {
      window.removeEventListener("storage", sync);
      window.removeEventListener(EVENEMENT, interne);
    };
  }, [jeu, defaut]);
  const choisir = (d: DeviseBudget) => {
    setDevise(d);
    try {
      localStorage.setItem(CLE[jeu], d);
    } catch {
      // Stockage indisponible : le choix vaut pour cette session seulement.
    }
    window.dispatchEvent(new CustomEvent(EVENEMENT, { detail: { jeu, devise: d } }));
  };
  return { devise, choisir };
}
