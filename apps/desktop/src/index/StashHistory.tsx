import { locale, t } from "@augur/ui";
import { useState } from "react";
import type { StashHistoryPoint, StashSnapshot } from "../bridge";

/** Point du tracé : position (0-1) et valeur. */
export type PointTrace = { x: number; y: number; at: string; chaos: number };

/**
 * Positions des relevés sur le tracé : x selon la date (relevé le plus ancien à
 * gauche), y entre le minimum et le maximum (0 en bas, 1 en haut). Une série
 * plate reste au milieu.
 */
export function tracer(history: StashHistoryPoint[]): PointTrace[] {
  const pts = history
    .map((p) => ({ t: Date.parse(p.at), at: p.at, chaos: p.chaos }))
    .filter((p) => Number.isFinite(p.t))
    .sort((a, b) => a.t - b.t);
  if (pts.length === 0) return [];
  const t0 = pts[0]!.t;
  const dt = pts[pts.length - 1]!.t - t0;
  const min = Math.min(...pts.map((p) => p.chaos));
  const max = Math.max(...pts.map((p) => p.chaos));
  return pts.map((p, i) => ({
    x: dt > 0 ? (p.t - t0) / dt : pts.length > 1 ? i / (pts.length - 1) : 0.5,
    y: max > min ? (p.chaos - min) / (max - min) : 0.5,
    at: p.at,
    chaos: p.chaos,
  }));
}

/** Onglets du dernier relevé, du plus précieux au moins précieux, avec l'écart sur le précédent. */
export function valeursOnglets(
  last: StashSnapshot,
  previous: StashSnapshot | null,
): {
  index: number;
  nom: string;
  chaos: number;
  objets: number;
  ecart: number | null;
}[] {
  const avant =
    previous && previous.ligue === last.ligue
      ? new Map(previous.onglets.map((o) => [o.index, o.chaos]))
      : null;
  return [...last.onglets]
    .sort((a, b) => b.chaos - a.chaos || a.index - b.index)
    .map((o) => {
      const v = avant?.get(o.index);
      return { ...o, ecart: v === undefined ? null : o.chaos - v };
    });
}

const LARGEUR = 600;
const HAUTEUR = 140;
const MARGE = 8;
const signe = (v: number) => (v > 0 ? "+" : v < 0 ? "−" : "");
const date = (iso: string) =>
  new Date(iso).toLocaleString(locale(), {
    day: "2-digit",
    month: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
  });

/** Valeur par onglet du dernier relevé. */
export function StashTabValues({
  last,
  previous,
  montant,
}: {
  last: StashSnapshot;
  previous: StashSnapshot | null;
  montant: (chaos: number) => string;
}) {
  const lignes = valeursOnglets(last, previous);
  if (lignes.length === 0) return null;
  const max = Math.max(...lignes.map((l) => l.chaos), 1);
  return (
    <div>
      <p className="mb-1 text-xs font-semibold uppercase tracking-wider text-text-subtle">
        {t("Valeur par onglet")}
      </p>
      <ul className="space-y-1 text-xs">
        {lignes.map((l) => (
          <li
            key={l.index}
            className="grid grid-cols-[minmax(0,10rem)_1fr_9rem_8rem] items-center gap-3"
          >
            <span className="truncate text-text-muted" title={l.nom}>
              {l.nom}
            </span>
            <span className="h-1.5 rounded-full bg-ink-700">
              <span
                className="block h-1.5 rounded-full bg-accent"
                style={{ width: `${Math.max(0, (l.chaos / max) * 100)}%` }}
              />
            </span>
            <span className="whitespace-nowrap text-right tabular-nums">
              {montant(l.chaos)}
            </span>
            <span
              className={`whitespace-nowrap text-right tabular-nums ${
                l.ecart === null || Math.round(l.ecart) === 0
                  ? "text-text-subtle"
                  : l.ecart > 0
                    ? "text-signal-gain"
                    : "text-signal-loss"
              }`}
            >
              {l.ecart === null || Math.round(l.ecart) === 0
                ? "—"
                : `${signe(l.ecart)}${montant(Math.abs(l.ecart))}`}
            </span>
          </li>
        ))}
      </ul>
    </div>
  );
}

/** Courbe de la valeur totale, relevé après relevé (ligue des coffres). */
export function StashHistoryChart({
  history,
  montant,
}: {
  history: StashHistoryPoint[];
  montant: (chaos: number) => string;
}) {
  const [survol, setSurvol] = useState<number | null>(null);
  const pts = tracer(history);
  if (pts.length < 2) {
    return (
      <div>
        <p className="mb-1 text-xs font-semibold uppercase tracking-wider text-text-subtle">
          {t("Historique")}
        </p>
        <p className="text-xs text-text-subtle">
          {t("La courbe apparaît à partir de deux relevés dans cette ligue.")}
        </p>
      </div>
    );
  }
  const px = (x: number) => MARGE + x * (LARGEUR - 2 * MARGE);
  const py = (y: number) => HAUTEUR - MARGE - y * (HAUTEUR - 2 * MARGE);
  const chemin = pts
    .map(
      (p, i) => `${i ? "L" : "M"}${px(p.x).toFixed(1)},${py(p.y).toFixed(1)}`,
    )
    .join(" ");
  const min = Math.min(...pts.map((p) => p.chaos));
  const max = Math.max(...pts.map((p) => p.chaos));
  const actif = survol === null ? null : (pts[survol] ?? null);

  const auPlusProche = (e: React.MouseEvent<SVGSVGElement>) => {
    const r = e.currentTarget.getBoundingClientRect();
    const x = ((e.clientX - r.left) / r.width) * LARGEUR;
    let best = 0;
    for (let i = 1; i < pts.length; i++) {
      if (Math.abs(px(pts[i]!.x) - x) < Math.abs(px(pts[best]!.x) - x))
        best = i;
    }
    setSurvol(best);
  };

  return (
    <div>
      <div className="mb-1 flex items-baseline justify-between gap-3">
        <p className="text-xs font-semibold uppercase tracking-wider text-text-subtle">
          {t("Historique ({n} relevés)", {
            n: pts.length.toLocaleString(locale()),
          })}
        </p>
        <p className="text-xs tabular-nums text-text-muted">
          {actif
            ? `${date(actif.at)} · ${montant(actif.chaos)}`
            : `${montant(min)} – ${montant(max)}`}
        </p>
      </div>
      <div className="relative">
        <svg
          viewBox={`0 0 ${LARGEUR} ${HAUTEUR}`}
          preserveAspectRatio="none"
          className="block h-36 w-full rounded-chip border border-ink-700"
          role="img"
          aria-label={t(
            "Valeur des coffres relevé après relevé, de {min} à {max}",
            { min: montant(min), max: montant(max) },
          )}
          onMouseMove={auPlusProche}
          onMouseLeave={() => setSurvol(null)}
        >
          <line
            x1={MARGE}
            x2={LARGEUR - MARGE}
            y1={py(0)}
            y2={py(0)}
            stroke="var(--color-ink-700)"
            strokeWidth={1}
            vectorEffect="non-scaling-stroke"
          />
          <line
            x1={MARGE}
            x2={LARGEUR - MARGE}
            y1={py(1)}
            y2={py(1)}
            stroke="var(--color-ink-700)"
            strokeWidth={1}
            strokeDasharray="3 4"
            vectorEffect="non-scaling-stroke"
          />
          <path
            d={chemin}
            fill="none"
            stroke="var(--color-accent)"
            strokeWidth={2}
            strokeLinejoin="round"
            strokeLinecap="round"
            vectorEffect="non-scaling-stroke"
          />
          {actif && (
            <line
              x1={px(actif.x)}
              x2={px(actif.x)}
              y1={MARGE}
              y2={HAUTEUR - MARGE}
              stroke="var(--color-signal-neutral)"
              strokeWidth={1}
              strokeDasharray="2 3"
              vectorEffect="non-scaling-stroke"
            />
          )}
        </svg>
        {actif && (
          <span
            className="pointer-events-none absolute size-2.5 -translate-x-1/2 -translate-y-1/2 rounded-full border-2 border-ink-950 bg-accent"
            style={{
              left: `${(px(actif.x) / LARGEUR) * 100}%`,
              top: `${(py(actif.y) / HAUTEUR) * 100}%`,
            }}
          />
        )}
      </div>
      <div className="mt-0.5 flex justify-between text-[11px] text-text-subtle">
        <span>{date(pts[0]!.at)}</span>
        <span>{date(pts[pts.length - 1]!.at)}</span>
      </div>
    </div>
  );
}
