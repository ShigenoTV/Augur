import type { SupportLevel } from "../types";
import { cx } from "../lib/cx";
import { nt, t } from "../lib/i18n";
import { Icon, type IconName } from "./Icon";

const config: Record<SupportLevel, { label: string; icon: IconName; className: string; title: string }> = {
  verified: {
    label: nt("Vérifié"),
    icon: "check",
    className: "text-signal-gain border-signal-gain/40 bg-signal-gain/10",
    title: nt("Archétype couvert par des cas de test validés en jeu."),
  },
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
