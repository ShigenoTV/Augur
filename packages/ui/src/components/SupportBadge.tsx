import type { SupportLevel } from "../types";
import { cx } from "../lib/cx";
import { nt, t } from "../lib/i18n";
import { Icon, type IconName } from "./Icon";

// Un calcul complet n'a pas de badge : seules les limites sont signalées.
const config: Record<Exclude<SupportLevel, "verified">, { label: string; icon: IconName; className: string; title: string }> = {
  approximate: {
    label: nt("Approximatif"),
    icon: "approx",
    className: "text-signal-warn border-signal-warn/40 bg-signal-warn/10",
    title: nt("Certaines mécaniques de ce build ne sont pas encore modélisées."),
  },
  unsupported: {
    label: nt("Non supporté"),
    icon: "ban",
    className: "text-signal-loss border-signal-loss/40 bg-signal-loss/10",
    title: nt("Augur ne sait pas encore calculer ce build : aucun chiffre n'est affiché."),
  },
};

export function SupportBadge({ level }: { level: SupportLevel }) {
  if (level === "verified") return null;
  const c = config[level];
  return (
    <span
      title={t(c.title)}
      className={cx(
        "inline-flex items-center gap-1 rounded-chip border px-1.5 py-px text-2xs font-semibold uppercase tracking-wide",
        c.className,
      )}
    >
      <Icon name={c.icon} size={12} />
      {t(c.label)}
    </span>
  );
}
