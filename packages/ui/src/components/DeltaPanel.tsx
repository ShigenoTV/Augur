import { useState } from "react";
import type { Confidence, ItemDelta, MechanicNote, PriceEstimate, StatDelta } from "../types";
import { cx } from "../lib/cx";
import { nt, t } from "../lib/i18n";
import { formatNumber, formatSignedNumber, formatSignedPercent } from "../lib/format";
import { elementLabel, mechanicLabel, slotLabel } from "../lib/labels";
import {
  computeVerdict,
  dpsPerExalted,
  headline,
  pointsTrend,
  ratio,
  trend,
  uncappedResistances,
  type Trend,
  type VerdictKind,
} from "../lib/verdict";
import { Icon } from "./Icon";

const trendColor: Record<Trend, string> = {
  up: "text-signal-gain",
  down: "text-signal-loss",
  flat: "text-signal-neutral",
};

const trendIcon = { up: "up", down: "down", flat: "flat" } as const;
const trendWord: Record<Trend, string> = { up: nt("hausse"), down: nt("baisse"), flat: nt("stable") };

const verdictStyle: Record<VerdictKind, string> = {
  upgrade: "text-signal-gain",
  downgrade: "text-signal-loss",
  tradeoff: "text-signal-warn",
  sidegrade: "text-signal-neutral",
};

const confidenceLabel: Record<Confidence, { text: string; className: string }> = {
  confirmed: { text: nt("confirmé"), className: "text-signal-gain" },
  measured: { text: nt("mesuré"), className: "text-signal-info" },
  assumed: { text: nt("supposé"), className: "text-signal-warn" },
};

/** Lignes affichées avant « et N autres », pour garder l'overlay compact. */
const MAX_DETAILS = 12;

/** Une mécanique du cadre « approximatif » ; un clic déplie ce qu'elle ignore. */
function NoteRow({ note }: { note: MechanicNote }) {
  const [open, setOpen] = useState(false);
  const details = note.details ?? [];
  const label = (
    <>
      <span>
        {mechanicLabel(note.mechanic)}
        {details.length > 0 && <span className="text-text-subtle"> ({details.length})</span>}
      </span>
      <span className={cx("shrink-0", confidenceLabel[note.confidence].className)}>
        {t(confidenceLabel[note.confidence].text)}
      </span>
    </>
  );
  if (details.length === 0) {
    return <li className="flex justify-between gap-2">{label}</li>;
  }
  const shown = details.slice(0, MAX_DETAILS);
  return (
    <li>
      <button
        type="button"
        onClick={() => setOpen((v) => !v)}
        aria-expanded={open}
        className="flex w-full justify-between gap-2 text-left hover:text-text"
      >
        {label}
      </button>
      {open && (
        <ul className="mb-1 ml-2 mt-0.5 space-y-0.5 border-l border-ink-700 pl-2 text-2xs text-text-subtle">
          {shown.map((d, i) => (
            <li key={i} className="break-words">
              {d}
            </li>
          ))}
          {details.length > shown.length && <li>{t("et {n} autres", { n: details.length - shown.length })}</li>}
        </ul>
      )}
    </li>
  );
}

type RowKind = "relative" | "points";

function StatRow({
  label,
  delta,
  kind,
  cap,
  emphasis = false,
}: {
  label: string;
  delta: StatDelta;
  kind: RowKind;
  cap?: number;
  emphasis?: boolean;
}) {
  const tr = kind === "relative" ? trend(delta) : pointsTrend(delta);
  const diff = delta.after - delta.before;
  const capped = cap !== undefined && delta.after >= cap;
  return (
    <div
      className={cx("grid grid-cols-[1fr_auto_4.5rem] items-baseline gap-x-3", emphasis ? "text-base" : "text-sm")}
      aria-label={`${label}${t(" : ")}${t(trendWord[tr])}`}
    >
      <dt className="truncate text-text-muted">{label}</dt>
      <dd className="text-right tabular-nums text-text-subtle">
        {formatNumber(delta.before)} → {formatNumber(delta.after)}
        {capped && <span className="ml-1 text-2xs">(max)</span>}
      </dd>
      <dd className={cx("flex items-center justify-end gap-1 font-semibold tabular-nums", trendColor[tr])}>
        <Icon name={trendIcon[tr]} size={10} />
        {kind === "relative" ? formatSignedPercent(ratio(delta)) : t("{n} pts", { n: formatSignedNumber(diff) })}
      </dd>
    </div>
  );
}

export interface DeltaPanelProps {
  delta: ItemDelta;
  price?: PriceEstimate;
  exaltedPerDivine?: number;
  /** Overlay compact : verdict, gain principal et alertes seulement. */
  compact?: boolean;
}

/**
 * Le cœur de l'overlay : « cet objet améliore-t-il MON personnage ? ».
 * Le verdict et le delta de DPS sont lisibles en un coup d'œil ; le détail
 * suit, puis les alertes (résistances qui décrochent, calcul approximatif).
 */
export function DeltaPanel({ delta, price, exaltedPerDivine, compact = false }: DeltaPanelProps) {
  if (delta.support === "unsupported") {
    if (compact) {
      return (
        <p className="flex items-center gap-1.5 text-xs text-text-muted">
          <Icon name="ban" size={12} className="shrink-0 text-signal-loss" />
          {t("Archétype pas encore pris en charge.")}
        </p>
      );
    }
    return (
      <div className="flex gap-2 rounded-panel border border-signal-loss/30 bg-signal-loss/5 p-3 text-sm text-text-muted">
        <Icon name="ban" className="mt-0.5 shrink-0 text-signal-loss" />
        <p>
          {t("Ton archétype n'est pas encore pris en charge : Augur préfère ne rien afficher plutôt qu'un chiffre faux. Le prix reste disponible.")}
        </p>
      </div>
    );
  }

  const verdict = computeVerdict(delta);
  const tete = headline(delta);
  const nomTete = tete.stat === "ehp" ? "EHP" : "DPS";
  const warnings = uncappedResistances(delta);
  const perEx = dpsPerExalted(delta, price, exaltedPerDivine);
  const approx = delta.support === "approximate";
  const notes = delta.mechanics.filter((m) => m.confidence !== "confirmed");

  return (
    <section aria-label={t("Comparaison avec ton équipement")} className={compact ? "space-y-2" : "space-y-3"}>
      <div className="flex items-end justify-between gap-3">
        <div>
          <p className={cx("text-xs font-semibold uppercase tracking-wider", verdictStyle[verdict.kind])}>
            {t(verdict.label)}
          </p>
          <p
            className={cx("flex items-center gap-1.5 text-verdict font-bold tabular-nums", trendColor[tete.trend])}
            aria-label={`${nomTete} ${formatSignedPercent(tete.ratio)}`}
          >
            <Icon name={trendIcon[tete.trend]} size={18} />
            {approx && <span className="text-signal-warn">≈</span>}
            {formatSignedPercent(tete.ratio)}
            <span className="self-end pb-1 text-sm font-medium text-text-muted">{nomTete}</span>
          </p>
          {delta.skill && (
            <p className="truncate text-2xs text-text-subtle">{t("DPS de {competence}", { competence: delta.skill })}</p>
          )}
        </div>
        {perEx !== undefined && (
          <div className="text-right">
            <p className="text-lg font-semibold tabular-nums text-accent">{formatSignedNumber(perEx)}</p>
            <p className="text-2xs text-text-subtle">{t("DPS par exalt")}</p>
          </div>
        )}
      </div>

      {!compact && (
        <p className="flex flex-wrap items-center gap-x-2 text-xs text-text-subtle">
          <span>
            {slotLabel(delta.slot)}
            {delta.weaponSet && ` · ${t("set d'armes {n}", { n: ["I", "II", "III"][delta.weaponSet - 1] ?? String(delta.weaponSet) })}`}
          </span>
          {delta.equippedName && (
            <span className="truncate">
              {t("remplace")} <span className="text-text-muted">{delta.equippedName}</span>
            </span>
          )}
        </p>
      )}

      {!compact && (
        <dl className="space-y-1">
          <StatRow label={t("DPS total")} delta={delta.dps} kind="relative" emphasis />
          {/* EHP à zéro des deux côtés : pas encore calculé, la ligne serait trompeuse. */}
          {(delta.ehp.before !== 0 || delta.ehp.after !== 0) && (
            <StatRow label="EHP" delta={delta.ehp} kind="relative" emphasis />
          )}
          {delta.resistances.map((r) => (
            <StatRow key={r.element} label={elementLabel(r.element)} delta={r} kind="points" cap={r.cap} />
          ))}
          {delta.spirit && <StatRow label={t("Spirit disponible")} delta={delta.spirit} kind="points" />}
        </dl>
      )}

      {warnings.length > 0 && (
        <ul className="space-y-1" aria-label={t("Alertes")}>
          {warnings.map((w) => (
            <li
              key={w.element}
              className="flex items-center gap-2 rounded-chip bg-signal-loss/10 px-2 py-1 text-xs font-medium text-signal-loss"
            >
              <Icon name="alert" size={12} className="shrink-0" />
              {t("{res} sous le plafond ({after} / {cap})", { res: elementLabel(w.element), after: w.after, cap: w.cap })}
            </li>
          ))}
        </ul>
      )}

      {!compact && notes.length > 0 && (
        <div
          className={cx(
            "rounded-chip border px-2 py-1.5 text-xs text-text-muted",
            approx ? "border-signal-warn/30 bg-signal-warn/5" : "border-ink-700",
          )}
        >
          <p className={cx("mb-0.5 flex items-center gap-1 font-semibold", approx ? "text-signal-warn" : "text-text-muted")}>
            <Icon name="approx" size={12} /> {approx ? t("Calcul approximatif") : t("Mécaniques à confirmer")}
          </p>
          <ul className="space-y-0.5">
            {notes.map((n) => (
              <NoteRow key={n.mechanic} note={n} />
            ))}
          </ul>
        </div>
      )}
    </section>
  );
}
