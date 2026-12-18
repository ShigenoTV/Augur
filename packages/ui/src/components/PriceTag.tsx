import type { PriceEstimate, PricingState, RateLimitStatus } from "../types";
import { cx } from "../lib/cx";
import { t } from "../lib/i18n";
import { formatAge, formatDuration, formatPrice } from "../lib/format";
import { priceSourceLabel } from "../lib/labels";
import { useCountdown } from "../lib/useCountdown";
import { Icon } from "./Icon";

export function Shimmer({ className }: { className?: string }) {
  return (
    <span
      aria-hidden="true"
      className={cx(
        "inline-block rounded-chip bg-[linear-gradient(90deg,var(--color-ink-800),var(--color-ink-700),var(--color-ink-800))] bg-[length:200px_100%] motion-safe:animate-[augur-shimmer_1.2s_linear_infinite]",
        className,
      )}
    />
  );
}

/** Agrège les politiques GGG : total en file, restriction la plus longue. */
export function summarizeRateLimit(status: RateLimitStatus): { queued: number; blockedForMs: number | undefined } {
  let queued = 0;
  let blocked: number | undefined;
  for (const p of status.policies) {
    queued += p.queued;
    if (p.blockedForMs !== null && p.blockedForMs > 0) blocked = Math.max(blocked ?? 0, p.blockedForMs);
  }
  return { queued, blockedForMs: blocked };
}

/**
 * File d'attente du rate limiter local. Le budget de requêtes est celui du
 * joueur : on l'affiche au lieu de le cacher (plan fondateur §1.3).
 */
export function RateLimitNotice({ status }: { status: RateLimitStatus }) {
  const { queued, blockedForMs } = summarizeRateLimit(status);
  const blocked = useCountdown(blockedForMs);
  if (blocked !== undefined && blocked > 0) {
    return (
      <p className="flex items-center gap-1.5 text-xs text-signal-warn" role="status">
        <Icon name="pause" size={12} />
        {t("Limite du site de trade atteinte : reprise dans {duree}", { duree: formatDuration(blocked) })}
      </p>
    );
  }
  if (queued === 0) return null;
  return (
    <p className="flex items-center gap-1.5 text-xs text-text-subtle" role="status">
      <Icon name="clock" size={12} />
      {queued > 1
        ? t("{n} recherches en file, lancées dès que le site de trade le permet", { n: queued })
        : t("{n} recherche en file, lancée dès que le site de trade le permet", { n: queued })}
    </p>
  );
}

export interface PriceTagProps {
  pricing: PricingState;
  price?: PriceEstimate;
  rateLimit?: RateLimitStatus;
  /** Précision affichée à la place du message par défaut (pas de cote, erreur…). */
  note?: string;
  /** Raccourci de la cote trade, proposé quand l'objet n'a pas de cote automatique. */
  priceCheckKey?: string;
  /** Mise en avant (haut de l'overlay) : encadré doré et prix en gros. */
  prominent?: boolean;
  now?: Date;
}

/** Encadré doré du prix mis en avant en haut de l'overlay. */
export const prixEnAvant = "rounded-chip border border-accent/40 bg-accent/5 px-2.5 py-2";

/** Prix médian, fourchette, âge et source. Un prix vieux est montré comme tel. */
export function PriceTag(props: PriceTagProps) {
  const contenu = <PriceTagContent {...props} />;
  // Encadré seulement quand il y a un prix (ou qu'il arrive) : un simple « pas de cote » reste discret.
  if (!props.prominent || (!props.price && props.pricing !== "pending")) return contenu;
  return <div className={prixEnAvant}>{contenu}</div>;
}

function PriceTagContent({ pricing, price, rateLimit, note, priceCheckKey, prominent, now }: PriceTagProps) {
  if (pricing === "disabled") {
    return <p className="text-xs text-text-subtle">{t("Prix désactivé temporairement.")}</p>;
  }
  if ((pricing === "unavailable" || pricing === "unpriced") && !price) {
    const texte =
      (note && t(note)) ??
      (pricing === "unpriced"
        ? priceCheckKey
          ? t("Pas de cote automatique : {touche} pour coter sur le trade.", { touche: priceCheckKey })
          : t("Pas de cote automatique pour cet objet.")
        : t("Prix indisponible pour l'instant."));
    return (
      <div className="space-y-1">
        <p className={cx("flex items-center gap-1.5 text-xs", pricing === "unavailable" ? "text-signal-warn" : "text-text-subtle")}>
          <Icon name="info" size={12} /> {texte}
        </p>
        {note && pricing === "unpriced" && priceCheckKey && (
          <p className="text-2xs text-text-subtle">{t("{touche} pour coter sur le trade.", { touche: priceCheckKey })}</p>
        )}
        {rateLimit && <RateLimitNotice status={rateLimit} />}
      </div>
    );
  }
  if (pricing === "pending" && !price) {
    return (
      <div className="space-y-1.5" aria-busy="true" aria-label={t("Recherche du prix en cours")}>
        <div className="flex items-baseline justify-between">
          <span className="text-xs text-text-subtle">{t("Prix")}</span>
          <Shimmer className={prominent ? "h-7 w-24" : "h-5 w-20"} />
        </div>
        {rateLimit && <RateLimitNotice status={rateLimit} />}
      </div>
    );
  }
  if (!price) return null;

  const pile = price.quantity !== undefined && price.quantity > 1;
  const plage = price.low !== price.high;
  return (
    <div className="space-y-1">
      <div className="flex items-baseline justify-between gap-3">
        <span className="text-xs text-text-subtle">{pile ? t("Prix de la pile ({n})", { n: price.quantity ?? 0 }) : t("Prix")}</span>
        <span
          className={cx(
            "font-semibold tabular-nums",
            prominent ? "text-2xl leading-none" : "text-lg",
            price.stale ? "text-text-muted" : prominent ? "text-accent-strong" : "text-text-primary",
          )}
        >
          {formatPrice(price.median, price.currency)}
        </span>
      </div>
      <p className="flex items-center justify-between gap-3 text-2xs text-text-subtle">
        <span className="tabular-nums">
          {pile && price.unitPrice !== undefined && t("{prix} l'unité", { prix: formatPrice(price.unitPrice, price.currency) })}
          {!pile && plage && `${formatPrice(price.low, price.currency)} – ${formatPrice(price.high, price.currency)}`}
          {price.source === "trade" && ` · ${price.sampleSize > 1 ? t("{n} annonces", { n: price.sampleSize }) : t("{n} annonce", { n: price.sampleSize })}`}
        </span>
        <span className={cx("flex items-center gap-1", price.stale && "text-signal-warn")}>
          {price.stale && <Icon name="clock" size={11} />}
          {/* Aucune source nommée dans l'appli (règle de Max) : l'âge seul, sauf pour une estimation. */}
          {price.source === "model" && `${priceSourceLabel(price.source)} · `}
          {formatAge(price.observedAt, now)}
        </span>
      </p>
      {price.trend && <PriceTrendLine trend={price.trend} />}
      {note && <p className="text-2xs text-text-subtle">{t(note)}</p>}
      {rateLimit && <RateLimitNotice status={rateLimit} />}
    </div>
  );
}

/** Points d'une petite courbe (largeur × hauteur) pour une suite de valeurs. */
export function trendPath(points: number[], width: number, height: number): string {
  if (points.length < 2) return "";
  const min = Math.min(...points);
  const max = Math.max(...points);
  const span = max - min || 1;
  return points
    .map((v, i) => {
      const x = (i / (points.length - 1)) * width;
      const y = height - ((v - min) / span) * height;
      return `${i === 0 ? "M" : "L"}${x.toFixed(1)},${y.toFixed(1)}`;
    })
    .join(" ");
}

/** Évolution du cours sur 7 jours : variation et petite courbe. */
function PriceTrendLine({ trend }: { trend: NonNullable<PriceEstimate["trend"]> }) {
  const hausse = trend.change > 0;
  const couleur = Math.abs(trend.change) < 1 ? "text-text-subtle" : hausse ? "text-signal-gain" : "text-signal-loss";
  const signe = hausse ? "+" : "";
  return (
    <p className={cx("flex items-center gap-1.5 text-2xs tabular-nums", couleur)}>
      <svg width="48" height="12" viewBox="0 0 48 12" aria-hidden="true" className="overflow-visible">
        <path d={trendPath(trend.points, 48, 12)} fill="none" stroke="currentColor" strokeWidth="1.2" />
      </svg>
      {t("7 jours : {v} %", { v: `${signe}${trend.change.toLocaleString(undefined, { maximumFractionDigits: 1 })}` })}
    </p>
  );
}
