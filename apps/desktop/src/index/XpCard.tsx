import { cx, t } from "@augur/ui";
import { useEffect, useState } from "react";
import { commands, isAppError, isTauri, on, type XpStatus } from "../bridge";
import { xpCouleur, xpMarge } from "./xp";

const APERCU: XpStatus = { niveau: 62, niveauZone: 65, multiplicateur: 100, marge: 4 };

/** Suivi d'XP : niveau du personnage et de la zone (Client.txt), multiplicateur d'XP. */
export function XpCard() {
  const [xp, setXp] = useState<XpStatus | null>(isTauri() ? null : APERCU);
  const [erreur, setErreur] = useState<string | null>(null);
  const echec = (e: unknown) => setErreur(isAppError(e) ? e.message : String(e));

  useEffect(() => {
    if (!isTauri()) return;
    void commands.getXpStatus().then(setXp).catch(echec);
    const unlisten = on.xpChanged(setXp);
    return () => void unlisten.then((f) => f());
  }, []);

  const regler = (sens: 1 | -1) => {
    const n = Math.min(100, Math.max(1, (xp?.niveau ?? 1) + sens));
    if (!isTauri()) return setXp((x) => (x ? { ...x, niveau: n } : x));
    setErreur(null);
    void commands.setXpLevel(n).then(setXp).catch(echec);
  };

  return (
    <div className="space-y-2 text-sm">
      <div className="flex flex-wrap items-center gap-6">
        <div>
          <p className="text-xs text-text-subtle">{t("Personnage")}</p>
          <p className="flex items-center gap-1">
            <button type="button" onClick={() => regler(-1)} className="px-1 text-text-subtle hover:text-text-primary" aria-label={t("Niveau −1")}>
              −
            </button>
            <span className="min-w-[2.5em] text-center font-mono text-lg tabular-nums">{xp?.niveau ?? "–"}</span>
            <button type="button" onClick={() => regler(1)} className="px-1 text-text-subtle hover:text-text-primary" aria-label={t("Niveau +1")}>
              +
            </button>
          </p>
        </div>
        <div>
          <p className="text-xs text-text-subtle">{t("Zone")}</p>
          <p className="font-mono text-lg tabular-nums">{xp?.niveauZone ?? "–"}</p>
        </div>
        <div>
          <p className="text-xs text-text-subtle">{t("XP gagnée")}</p>
          <p className={cx("font-mono text-lg tabular-nums", xpCouleur(xp?.multiplicateur ?? null))}>
            {xp?.multiplicateur != null ? `${xp.multiplicateur} %` : "–"}
          </p>
        </div>
        <div>
          <p className="text-xs text-text-subtle">{t("Marge")}</p>
          <p className="font-mono text-lg tabular-nums">{xp?.marge ?? "–"}</p>
        </div>
      </div>
      <p className="text-xs text-text-muted">{t(xpMarge(xp))}</p>
      <p className="text-xs text-text-subtle">
        {t("Niveaux lus dans Client.txt (montée de niveau, zone générée ; villes et refuges ignorés). Avant la première montée de niveau lue, règle le niveau avec − / +. Les pénalités des niveaux 95 et plus ne sont pas comptées.")}
      </p>
      {erreur && <p className="text-xs text-signal-warn">{t(erreur)}</p>}
    </div>
  );
}
