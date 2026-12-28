import { cx, t, tn, type ParsedItem } from "@augur/ui";
import type { WaystoneDecision, WaystoneSettings } from "../bridge";
import { bilan, decisionOf, waystoneMods } from "./waystone";

const COULEUR: Record<WaystoneDecision, string> = {
  danger: "border-signal-loss text-signal-loss",
  warning: "border-signal-warn text-signal-warn",
  desirable: "border-signal-gain text-signal-gain",
};

/** Contrôle d'une Waystone (PoE 2) ou d'une carte (PoE 1) copiée : mods surlignés, clic pour marquer, trois profils. */
export function WaystonePanel({
  item,
  settings,
  game = "poe2",
  onToggle,
  onProfile,
}: {
  item: ParsedItem;
  settings: WaystoneSettings;
  game?: "poe1" | "poe2";
  onToggle: (text: string) => void;
  onProfile: (profile: number) => void;
}) {
  const mods = waystoneMods(item);
  const b = bilan(settings, mods);
  return (
    <div className="mb-1 max-w-[420px] rounded-panel border border-ink-700 bg-ink-900 px-3 py-2 text-[11px]" style={{ zoom: "var(--augur-scale)" }}>
      <div className="mb-1 flex items-center gap-2">
        <p className={cx("flex-1 font-semibold", b.danger > 0 ? "text-signal-loss" : "text-text-primary")}>
          {b.danger > 0
            ? tn(b.danger, "{n} mod à éviter", "{n} mods à éviter")
            : b.warning > 0
              ? tn(b.warning, "{n} mod gênant", "{n} mods gênants")
              : t("Aucun mod à éviter")}
          {b.desirable > 0 && ` · ${tn(b.desirable, "{n} voulu", "{n} voulus")}`}
        </p>
        <div role="radiogroup" aria-label={t("Profil")} className="flex gap-1">
          {[0, 1, 2].map((p) => (
            <button
              key={p}
              type="button"
              role="radio"
              aria-checked={settings.profile === p}
              onClick={() => onProfile(p)}
              className={cx(
                "rounded-chip border px-1.5",
                settings.profile === p ? "border-accent text-accent" : "border-ink-600 text-text-subtle hover:text-text-muted",
              )}
            >
              {p + 1}
            </button>
          ))}
        </div>
      </div>
      {mods.length === 0 ? (
        <p className="text-text-subtle">
          {game === "poe1"
            ? item.unidentified
              ? t("Carte non identifiée : mods inconnus.")
              : t("Aucun mod sur cette carte.")
            : t("Aucun mod sur cette Waystone.")}
        </p>
      ) : (
        <ul className="space-y-0.5">
          {mods.map((m, i) => {
            const d = decisionOf(settings, m.text);
            return (
              <li key={i}>
                <button
                  type="button"
                  onClick={() => onToggle(m.text)}
                  className={cx(
                    "w-full rounded border-l-2 px-1.5 py-0.5 text-left hover:bg-ink-800",
                    d ? COULEUR[d] : "border-transparent text-text-muted",
                  )}
                >
                  {m.text}
                </button>
              </li>
            );
          })}
        </ul>
      )}
      <p className="mt-1 text-text-subtle">{t("Clic sur un mod : à éviter, gênant, voulu, puis sans marque.")}</p>
    </div>
  );
}
