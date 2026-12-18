import { cx, t } from "@augur/ui";

/**
 * Unique non identifié (comme Exiled Exchange 2) : les uniques qui peuvent avoir cette base. Un clic
 * cote l'unique choisi (une recherche), sans l'identifier en jeu.
 */
export function UniquesPossibles({
  base,
  names,
  chosen,
  busy,
  onPick,
}: {
  base: string;
  names: string[];
  chosen: string | null;
  busy: boolean;
  onPick: (name: string) => void;
}) {
  return (
    <div className="mb-1 max-w-[420px] rounded-panel border border-ink-700 bg-ink-900 px-3 py-2 text-[11px]" style={{ zoom: "var(--augur-scale)" }}>
      <p className="mb-1 font-semibold text-text-primary">{t("Uniques possibles sur {base} :", { base })}</p>
      <div className="flex flex-wrap gap-1">
        {names.map((n) => (
          <button
            key={n}
            type="button"
            disabled={busy}
            onClick={() => onPick(n)}
            className={cx(
              "rounded-chip border px-1.5 py-0.5 disabled:opacity-50",
              chosen === n ? "border-accent text-accent" : "border-ink-600 text-text-muted hover:text-text-primary",
            )}
          >
            {n}
          </button>
        ))}
      </div>
      <p className="mt-1 text-text-subtle">{t("Clic sur un unique : sa cote, comme s'il était identifié.")}</p>
    </div>
  );
}
