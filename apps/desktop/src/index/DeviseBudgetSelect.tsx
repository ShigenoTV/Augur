import { t } from "@augur/ui";
import {
  courtDevise,
  deviseCalcul,
  deviseEffective,
  DEVISES_BUDGET,
  disponible,
  useDeviseBudget,
  versCalcul,
  type CoursBudget,
  type DeviseBudget,
  type JeuBudget,
} from "./deviseBudget";

/**
 * Monnaie de saisie d'un budget, prête à l'emploi : choix gardé (commun à tous les champs du jeu),
 * monnaie effective (celle des calculs tant que le cours de la monnaie choisie est inconnu) et
 * conversion du montant saisi dans la monnaie des calculs.
 */
export function useBudgetSaisi(jeu: JeuBudget, cours: CoursBudget, defaut?: DeviseBudget) {
  const { devise: choisie, choisir } = useDeviseBudget(jeu, defaut);
  const devise = deviseEffective(jeu, choisie, cours);
  return {
    jeu,
    cours,
    devise,
    choisir,
    court: courtDevise(jeu, devise),
    /** Montant saisi → monnaie des calculs (Exalted en PoE 2, Chaos en PoE 1). */
    versCalcul: (saisi: number | null) => versCalcul(saisi, jeu, devise, cours),
  };
}

export type BudgetSaisi = ReturnType<typeof useBudgetSaisi>;

/** Liste « exalts / chaos / divines » à côté d'un champ budget. */
export function DeviseBudgetSelect({ b, className }: { b: BudgetSaisi; className: string }) {
  return (
    <select
      value={b.devise}
      onChange={(e) => b.choisir(e.target.value as DeviseBudget)}
      aria-label={t("Monnaie du budget")}
      className={className}
    >
      {DEVISES_BUDGET[b.jeu].map((d) => {
        const ok = disponible(b.jeu, d.id, b.cours);
        return (
          <option key={d.id} value={d.id} disabled={!ok} title={ok ? undefined : t("Cours du marché inconnu : actualise les prix dans la Forge.")}>
            {t(d.nom)}
          </option>
        );
      })}
    </select>
  );
}

/** « Soit N exalts au cours du marché. » sous un budget saisi dans une autre monnaie. */
export function ConversionBudget({
  b,
  montant,
  format,
  className = "text-xs text-text-subtle",
}: {
  b: BudgetSaisi;
  /** Montant converti, dans la monnaie des calculs. */
  montant: number | null;
  /** Format d'un montant dans la monnaie des calculs. */
  format: (v: number) => string;
  className?: string;
}) {
  if (montant === null || b.devise === deviseCalcul(b.jeu)) return null;
  return <p className={className}>{t("Soit {montant} au cours du marché.", { montant: format(montant) })}</p>;
}

/**
 * Variante à boutons (« ex | c | div ») pour l'overlay, qui se manie à la souris : une liste
 * déroulante native y est peu fiable.
 */
export function DeviseBudgetBoutons({ b }: { b: BudgetSaisi }) {
  return (
    <span role="radiogroup" aria-label={t("Monnaie du budget")} className="inline-flex overflow-hidden rounded-chip border border-ink-700">
      {DEVISES_BUDGET[b.jeu].map((d) => {
        const ok = disponible(b.jeu, d.id, b.cours);
        const actif = b.devise === d.id;
        return (
          <button
            key={d.id}
            type="button"
            role="radio"
            aria-checked={actif}
            disabled={!ok}
            title={ok ? t(d.nom) : t("Cours du marché inconnu : actualise les prix dans la Forge.")}
            onClick={() => b.choisir(d.id)}
            className={`px-1.5 py-0.5 disabled:opacity-40 ${actif ? "bg-accent font-semibold text-accent-ink" : "bg-ink-950 text-text-muted hover:bg-ink-800"}`}
          >
            {d.court}
          </button>
        );
      })}
    </span>
  );
}
