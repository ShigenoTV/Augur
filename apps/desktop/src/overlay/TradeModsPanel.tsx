import { cx, t } from "@augur/ui";
import type { TradeMod } from "../bridge";
import { countEnabled, formatValue, stepValue } from "./tradeMods";

/**
 * Sous la cote Alt+D : les mods de l'objet à cocher pour la recherche de trade, leur valeur
 * ajustable (− / +, ou molette), et la relance de la cote. Tout se fait à la souris : l'overlay ne
 * prend jamais le focus clavier au jeu.
 */
export function TradeModsPanel({
  mods,
  open,
  busy,
  hotkey,
  onToggleOpen,
  onChange,
  onRun,
}: {
  mods: TradeMod[];
  open: boolean;
  busy: boolean;
  hotkey: string;
  onToggleOpen: () => void;
  onChange: (mods: TradeMod[]) => void;
  onRun: () => void;
}) {
  const { enabled, searchable } = countEnabled(mods);
  const set = (i: number, over: Partial<TradeMod>) => onChange(mods.map((m, j) => (j === i ? { ...m, ...over } : m)));
  const step = (i: number, sens: 1 | -1) => {
    const v = mods[i]?.value;
    if (v == null) return;
    set(i, { value: stepValue(v, sens), enabled: true });
  };
  return (
    <div className="mt-1 max-w-[360px] rounded-panel border border-ink-700 bg-ink-900 px-3 py-2 text-[11px]">
      <button type="button" onClick={onToggleOpen} aria-expanded={open} className="text-text-subtle hover:text-text-muted">
        {open ? "▾ " : "▸ "}
        {t("Mods cherchés : {n} sur {total}", { n: enabled, total: searchable })}
      </button>
      {open && (
        <>
          <ul className="mt-1 space-y-0.5">
            {mods.map((m, i) => (
              <li key={i} className={cx("flex items-center gap-1.5", !m.searchable && "opacity-50")}>
                <button
                  type="button"
                  role="checkbox"
                  aria-checked={m.searchable && m.enabled}
                  disabled={!m.searchable || busy}
                  onClick={() => set(i, { enabled: !m.enabled })}
                  title={m.searchable ? undefined : t("Le site de trade ne sait pas chercher ce mod")}
                  className="flex min-w-0 flex-1 items-center gap-1.5 text-left"
                >
                  <span
                    aria-hidden
                    className={cx(
                      "inline-flex size-3 shrink-0 items-center justify-center rounded-sm border text-[9px] leading-none",
                      m.searchable && m.enabled ? "border-accent bg-accent text-accent-ink" : "border-ink-600",
                    )}
                  >
                    {m.searchable && m.enabled ? "✓" : ""}
                  </span>
                  <span className={cx("truncate", m.searchable && m.enabled ? "text-text-primary" : "text-text-subtle")} title={m.text}>
                    {m.text}
                  </span>
                </button>
                {m.searchable && m.value != null && (
                  <span
                    className="flex shrink-0 items-center gap-0.5 tabular-nums"
                    onWheel={(e) => !busy && step(i, e.deltaY < 0 ? 1 : -1)}
                    title={t("Valeur demandée au trade (molette ou − / +)")}
                  >
                    <button type="button" disabled={busy} onClick={() => step(i, -1)} className="px-1 text-text-subtle hover:text-text-primary">
                      −
                    </button>
                    <span className="min-w-[2.5em] text-center text-text-muted">{formatValue(m.value)}</span>
                    <button type="button" disabled={busy} onClick={() => step(i, 1)} className="px-1 text-text-subtle hover:text-text-primary">
                      +
                    </button>
                  </span>
                )}
              </li>
            ))}
          </ul>
          <button type="button" disabled={busy} onClick={onRun} className="mt-1.5 text-accent hover:underline disabled:opacity-50">
            {busy ? t("Cote en cours…") : t("Relancer la cote avec ces mods ({raccourci})", { raccourci: hotkey })}
          </button>
          {enabled === 0 && <p className="text-text-subtle">{t("Aucun mod coché : seule la base sera cotée.")}</p>}
        </>
      )}
    </div>
  );
}
