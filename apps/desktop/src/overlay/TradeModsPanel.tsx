import { cx, t } from "@augur/ui";
import { VENDEURS, VENDEURS_LIBELLES, type PriceSellers, type TradeMod } from "../bridge";
import { countEnabled, formatValue, stepValue } from "./tradeMods";

/** Case à cocher dessinée (bouton) : l'overlay ne prend jamais le focus clavier au jeu. */
function Case({ checked }: { checked: boolean }) {
  return (
    <span
      aria-hidden
      className={cx(
        "inline-flex size-3.5 shrink-0 items-center justify-center rounded-sm border text-[10px] leading-none",
        checked ? "border-accent bg-accent text-accent-ink" : "border-ink-600",
      )}
    >
      {checked ? "✓" : ""}
    </span>
  );
}

/**
 * Colonne de droite de l'overlay (même bloc que le prix), après une cote Alt+D : les mods de l'objet à cocher pour la recherche de
 * trade (résistances, attributs, vie, mana et vitesse cherchés en totaux, comme Exiled Exchange 2),
 * leur valeur ajustable (− / +, ou molette), la base ou toutes les bases, et la relance de la cote.
 * Tout se fait à la souris.
 */
export function TradeModsPanel({
  mods,
  base,
  busy,
  hotkey,
  onChange,
  onAnyBase,
  onRun,
  sellers,
  onSellers,
  onOpenTrade,
}: {
  mods: TradeMod[];
  base: { base: string; anyBase: boolean } | null;
  busy: boolean;
  hotkey: string;
  onChange: (mods: TradeMod[]) => void;
  onAnyBase: (anyBase: boolean) => void;
  onRun: () => void;
  /** Vendeurs cherchés ; changer relance la cote (une recherche). */
  sellers?: PriceSellers;
  onSellers?: (v: PriceSellers) => void;
  /** Ouvre la dernière recherche de la cote sur le site de trade (absent avant la première). */
  onOpenTrade?: () => void;
}) {
  const { enabled, searchable } = countEnabled(mods);
  const set = (i: number, over: Partial<TradeMod>) => onChange(mods.map((m, j) => (j === i ? { ...m, ...over } : m)));
  const step = (i: number, sens: 1 | -1) => {
    const v = mods[i]?.value;
    if (v == null) return;
    set(i, { value: stepValue(v, sens), enabled: true });
  };
  return (
    <div className="text-[12px]">
      <p className="mb-1 font-semibold text-text-muted">{t("Mods cherchés : {n} sur {total}", { n: enabled, total: searchable })}</p>
      {base && (
        <button
          type="button"
          role="checkbox"
          aria-checked={base.anyBase}
          disabled={busy}
          onClick={() => onAnyBase(!base.anyBase)}
          className="mb-1 flex w-full items-start gap-1.5 text-left"
          title={t("Chercher toutes les bases de la catégorie, pas seulement celle de l'objet")}
        >
          <span className="mt-px">
            <Case checked={base.anyBase} />
          </span>
          <span className={base.anyBase ? "text-text-primary" : "text-text-subtle"}>
            {t("Toutes les bases (pas seulement {base})", { base: base.base })}
          </span>
        </button>
      )}
      {sellers && onSellers && (
        <div role="radiogroup" aria-label={t("Vendeurs")} className="mb-1 flex flex-wrap gap-1">
          {VENDEURS.map((v) => (
            <button
              key={v}
              type="button"
              role="radio"
              aria-checked={sellers === v}
              disabled={busy}
              onClick={() => sellers !== v && onSellers(v)}
              className={cx(
                "rounded-chip border px-1.5 py-0.5 text-[11px] disabled:opacity-50",
                sellers === v ? "border-accent text-accent" : "border-ink-600 text-text-subtle hover:text-text-muted",
              )}
            >
              {VENDEURS_LIBELLES[v]}
            </button>
          ))}
        </div>
      )}
      <ul className="space-y-0.5 border-t border-ink-700 pt-1">
        {mods.map((m, i) => (
          <li key={i} className={cx("flex items-start gap-1.5", !m.searchable && "opacity-50")}>
            <button
              type="button"
              role="checkbox"
              aria-checked={m.searchable && m.enabled}
              disabled={!m.searchable || busy}
              onClick={() => set(i, { enabled: !m.enabled })}
              title={m.searchable ? m.text : t("Le site de trade ne sait pas chercher ce mod")}
              className="flex min-w-0 flex-1 items-start gap-1.5 text-left"
            >
              <span className="mt-px">
                <Case checked={m.searchable && m.enabled} />
              </span>
              <span className={cx("min-w-0 break-words leading-snug", m.searchable && m.enabled ? "text-text-primary" : "text-text-subtle")}>{m.text}</span>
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
      <div className="mt-1.5 flex flex-wrap items-center gap-x-3 gap-y-1">
        <button type="button" disabled={busy} onClick={onRun} className="text-left text-accent hover:underline disabled:opacity-50">
          {busy ? t("Cote en cours…") : t("Relancer la cote avec ces mods ({raccourci})", { raccourci: hotkey })}
        </button>
        {onOpenTrade && (
          <button
            type="button"
            disabled={busy}
            onClick={onOpenTrade}
            className="rounded border border-ink-600 px-2 py-0.5 text-text-muted hover:border-accent hover:text-text-primary disabled:opacity-50"
            title={t("Ouvre dans le navigateur la recherche de la dernière cote")}
          >
            {t("Ouvrir la recherche sur le trade ↗")}
          </button>
        )}
      </div>
      {enabled === 0 && <p className="text-text-subtle">{t("Aucun mod coché : seule la base sera cotée.")}</p>}
    </div>
  );
}
