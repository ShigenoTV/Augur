import { t } from "@augur/ui";
import { useEffect, useState } from "react";
import { commands, isAppError, isTauri, on, type ForgePlanRequest, type Game, type ReforgeItem, type ReforgeMod } from "../bridge";
import { formatGain, pobSlotLabel } from "./gap";

const btn = "rounded-chip px-3 py-1.5 text-sm font-semibold disabled:opacity-50";
const btnPrimary = `${btn} bg-accent text-accent-ink hover:bg-accent-strong`;
const btnLien = "text-xs text-accent hover:underline";
const message = (err: unknown) => (isAppError(err) ? err.message : String(err));

/** Perte en % lisible (« −4,5 % », « = » si le mod ne sert à rien). */
export function formatPerte(p: number | null): string {
  return p === null ? "—" : formatGain(-p);
}

/** Libellé du mod : côté, palier et marques (fracturé, établi). */
export function etiquettes(m: ReforgeMod): string[] {
  const e: string[] = [];
  if (m.cote === "prefix") e.push(t("Préfixe"));
  if (m.cote === "suffix") e.push(t("Suffixe"));
  if (m.palier !== null) e.push(t("palier {n}", { n: m.palier }));
  if (m.etabli) e.push(t("établi"));
  if (m.fracture) e.push(t("fracturé, ne se retire pas"));
  return e;
}

/** Le mod à reforger en priorité : le premier qui se retire (pas fracturé). */
export function aReforger(o: ReforgeItem): ReforgeMod | null {
  return o.mods.find((m) => !m.fracture) ?? null;
}

/**
 * Quel mod reforger : pour chaque rare porté par le personnage importé, ses mods
 * du moins coûteux au plus coûteux à perdre (DPS et EHP recalculés sans chacun).
 */
export function ReforgeCard({ game, onForge }: { game: Game; onForge: (demande: ForgePlanRequest) => void }) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [result, setResult] = useState<ReforgeItem[] | null>(null);
  const [ouvert, setOuvert] = useState<string | null>(null);

  // Un autre personnage : l'ancien classement ne vaut plus.
  useEffect(() => {
    if (!isTauri()) return;
    const unlisten = on.characterChanged(() => {
      setResult(null);
      setError(null);
    });
    return () => void unlisten.then((f) => f());
  }, []);

  async function classer() {
    setBusy(true);
    setError(null);
    try {
      const r = await commands.rankReforgeMods();
      setResult(r);
      setOuvert(null);
    } catch (err) {
      setError(message(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="space-y-3 text-sm">
      <p className="text-xs text-text-subtle">
        {t("Augur retire un à un les mods de chaque objet rare porté et recalcule le DPS et l'EHP. Le premier mod de la liste est celui qui coûte le moins à perdre : c'est lui à reforger.")}
      </p>
      <button type="button" onClick={() => void classer()} disabled={busy} className={btnPrimary}>
        {busy ? t("Calcul…") : result ? t("Recalculer") : t("Classer les mods")}
      </button>
      {busy && game === "poe1" && (
        <p className="text-xs text-text-subtle">{t("Path of Building recalcule le personnage sans chaque mod : quelques secondes.")}</p>
      )}
      {error && <p className="text-xs text-signal-loss">{error}</p>}
      {result && result.length === 0 && (
        <p className="text-text-muted">{t("Aucun objet rare non corrompu avec au moins deux mods n'est porté.")}</p>
      )}
      {result && result.length > 0 && (
        <ul className="space-y-2">
          {result.map((o) => (
            <Objet
              key={o.emplacement}
              o={o}
              ouvert={ouvert === o.emplacement}
              onBasculer={() => setOuvert(ouvert === o.emplacement ? null : o.emplacement)}
              onForge={game === "poe2" ? onForge : null}
            />
          ))}
        </ul>
      )}
    </div>
  );
}

function Objet({
  o,
  ouvert,
  onBasculer,
  onForge,
}: {
  o: ReforgeItem;
  ouvert: boolean;
  onBasculer: () => void;
  onForge: ((demande: ForgePlanRequest) => void) | null;
}) {
  const premier = aReforger(o);
  return (
    <li className="space-y-1 rounded-panel border border-ink-800 bg-ink-950 px-3 py-2">
      <button type="button" onClick={onBasculer} className="flex w-full items-baseline justify-between gap-2 text-left">
        <span>
          <span className="font-semibold text-text-primary">{pobSlotLabel(o.emplacement)}</span>{" "}
          <span className="text-text-muted">{o.objet}</span>
        </span>
        <span className="text-xs text-text-subtle">{ouvert ? t("Masquer") : t("{n} mods", { n: o.mods.length })}</span>
      </button>
      {premier && (
        <p className="text-text-primary">
          {t("À reforger : {mod}", { mod: premier.texte })}{" "}
          <span className="text-xs text-text-muted">({formatPerte(premier.perte)})</span>
        </p>
      )}
      {ouvert && (
        <ol className="space-y-1 pt-1">
          {o.mods.map((m, i) => (
            <li key={`${i}-${m.texte}`} className="flex flex-wrap items-baseline justify-between gap-2 border-t border-ink-800 pt-1">
              <span className={m.fracture ? "text-text-subtle" : "text-text-primary"}>
                {m.texte}
                {etiquettes(m).length > 0 && (
                  <span className="ml-1 text-xs text-text-subtle">· {etiquettes(m).join(" · ")}</span>
                )}
              </span>
              <span className="flex items-baseline gap-3 text-xs text-text-muted">
                {o.dpsCalcule && <span>{t("DPS {p}", { p: formatPerte(m.perteDps) })}</span>}
                <span>{t("EHP {p}", { p: formatPerte(m.perteEhp) })}</span>
                {onForge && m.demande && !m.fracture && (
                  <button type="button" onClick={() => m.demande && onForge(m.demande)} className={btnLien}>
                    {t("Reforger dans la Forge")}
                  </button>
                )}
              </span>
            </li>
          ))}
        </ol>
      )}
      {(!o.dpsCalcule || o.approximatif) && (
        <p className="text-xs text-signal-warn">
          {!o.dpsCalcule
            ? t("DPS non calculé pour cette compétence : seul l'EHP compte.")
            : t("Approximatif : des lignes de l'objet ou du personnage ne sont pas toutes comprises.")}
        </p>
      )}
    </li>
  );
}
