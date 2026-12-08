import { elementLabel, nt, t, tn } from "@augur/ui";
import { useCallback, useEffect, useState } from "react";
import { commands, isTauri, on, type BuildNumbers, type Game, type GapReport } from "../bridge";
import { CraftProposal } from "./CraftProposal";
import { formatStat, itemSummary, percentGap, pobSlotLabel, progress, sortItems } from "./gap";

/**
 * Écart entre le personnage actuel et le personnage cible : « où j'en suis,
 * où je vais ». Recalculé à chaque import ou suppression de l'un des deux.
 */
export function GapCard({ game }: { game: Game }) {
  const [report, setReport] = useState<GapReport | null>(null);
  const [loaded, setLoaded] = useState(false);

  const refresh = useCallback(() => {
    if (!isTauri()) {
      setLoaded(true);
      return;
    }
    void commands
      .getGap()
      .then(setReport)
      .catch(() => setReport(null))
      .finally(() => setLoaded(true));
  }, []);

  useEffect(() => {
    refresh();
    if (!isTauri()) return;
    const a = on.characterChanged(() => refresh());
    const b = on.targetChanged(() => refresh());
    return () => {
      void a.then((f) => f());
      void b.then((f) => f());
    };
  }, [refresh, game]);

  if (!loaded) return null;
  if (!report) {
    return (
      <p className="text-sm text-text-subtle">
        {t("Importe ton personnage actuel et un personnage cible (le build que tu vises) : Augur te montrera ce qui les sépare, emplacement par emplacement.")}
      </p>
    );
  }

  const n = report.numbers;
  const p = progress(report);
  const items = sortItems(report.items);

  return (
    <div className="space-y-4 text-sm">
      {report.otherClass && (
        <p className="text-xs text-signal-warn">
          {t("La cible est un autre personnage ({cible}, toi : {toi}) : l'arbre de passifs ne se compare pas vraiment.", { cible: report.targetClass, toi: report.currentClass })}
        </p>
      )}

      <NumbersTable current={n.current} target={n.target} />
      <p className="text-xs text-text-subtle">
        {n.source === "pob"
          ? t("Chiffres de Path of Building, tels qu'exportés avec chaque code. Un « — » : réexporte le code depuis Path of Building.")
          : t("Chiffres calculés par Augur, comme l'overlay (cible sans résistance, mana plein).")}
        {n.approximate && ` ${t("Approximatif : une partie des builds n'est pas encore traduite.")}`}
        {n.current.skill && n.target.skill && n.current.skill !== n.target.skill && (
          <> {t("Compétences différentes ({a} / {b}) : les DPS ne se comparent pas vraiment.", { a: n.current.skill, b: n.target.skill })}</>
        )}
      </p>

      <div className="space-y-2">
        <h3 className="font-semibold text-text-primary">
          {tn(p.reached, "Équipement : {n} emplacement atteint sur {total}", "Équipement : {n} emplacements atteints sur {total}", { total: p.total })}
        </h3>
        <ul className="space-y-1">
          {items.map((item) => {
            const reached = item.status === "reached";
            const details = item.missingMods.length + item.weakerMods.length > 0;
            const head = (
              <span className="flex flex-wrap items-baseline gap-x-2">
                <span className="w-32 shrink-0 font-semibold text-text-primary">{pobSlotLabel(item.slot)}</span>
                <span className={reached ? "text-signal-gain" : "text-text-muted"}>{itemSummary(item)}</span>
                {details && <span className="text-xs text-accent">{t("détail")}</span>}
              </span>
            );
            return (
              <li key={item.slot} className="rounded-panel border border-ink-800 bg-ink-950 px-3 py-1.5">
                {details ? (
                  <details>
                    <summary className="cursor-pointer list-none [&::-webkit-details-marker]:hidden">{head}</summary>
                    <div className="mt-1 space-y-0.5 pl-34 text-xs">
                      <p className="text-text-subtle">
                        {t("Actuel : {actuel} · Cible : {cible}", { actuel: item.current ?? t("rien"), cible: item.target ?? "?" })}
                      </p>
                      {item.missingMods.map((m) => (
                        <p key={`m-${m}`} className="text-signal-loss">
                          {t("Manque : {mod}", { mod: m })}
                        </p>
                      ))}
                      {item.weakerMods.map((m) => (
                        <p key={`w-${m.target}`} className="text-signal-warn">
                          {t("Plus faible : {actuel} (cible {cible})", { actuel: m.current, cible: m.target })}
                        </p>
                      ))}
                    </div>
                  </details>
                ) : (
                  head
                )}
              </li>
            );
          })}
        </ul>
      </div>

      {game === "poe2" && <CraftProposal items={report.items} />}

      <div className="grid grid-cols-2 gap-4">
        <div className="space-y-1">
          <h3 className="font-semibold text-text-primary">{t("Gemmes")}</h3>
          {report.missingSkills.length === 0 && report.missingSupports.length === 0 ? (
            <p className="text-signal-gain">{t("Toutes les gemmes de la cible sont là.")}</p>
          ) : (
            <ul className="space-y-0.5 text-text-muted">
              {report.missingSkills.map((s) => (
                <li key={`s-${s}`}>{t("Compétence manquante : {nom}", { nom: s })}</li>
              ))}
              {report.missingSupports.map((s) => (
                <li key={`p-${s.skill}-${s.support}`}>
                  {t("{competence} : support {support} manquant", { competence: s.skill, support: s.support })}
                </li>
              ))}
            </ul>
          )}
        </div>
        <div className="space-y-1">
          <h3 className="font-semibold text-text-primary">{t("Passifs")}</h3>
          <p className="text-text-muted">
            {report.passives.toTake === 0 && report.passives.toRemove === 0
              ? t("Arbre identique à la cible.")
              : t("{n} à prendre", { n: report.passives.toTake }) +
                (report.passives.toRemove > 0 ? `, ${t("{n} à retirer", { n: report.passives.toRemove })}` : "")}
          </p>
          <p className="text-xs text-text-subtle">
            {t("{actuel} passifs alloués, {cible} dans la cible", { actuel: report.passives.current, cible: report.passives.target })}
          </p>
        </div>
      </div>
    </div>
  );
}

function NumbersTable({ current, target }: { current: BuildNumbers; target: BuildNumbers }) {
  const rows: { label: string; a: number | null; b: number | null; pct?: boolean }[] = [
    { label: "DPS", a: current.dps, b: target.dps },
    { label: "EHP", a: current.ehp, b: target.ehp },
    { label: nt("Vie"), a: current.life, b: target.life },
    { label: nt("Bouclier d'énergie"), a: current.energyShield, b: target.energyShield },
  ];
  const elements = ["fire", "cold", "lightning", "chaos"] as const;
  for (const e of elements) {
    const a = current.resistances.find((r) => r.element === e);
    const b = target.resistances.find((r) => r.element === e);
    if (!a && !b) continue;
    rows.push({ label: elementLabel(e), a: a?.value ?? null, b: b?.value ?? null, pct: true });
  }
  const shown = rows.filter((r) => r.a !== null || r.b !== null);
  const fmt = (v: number | null, pct?: boolean) => (pct && v !== null ? `${Math.round(v)} %` : formatStat(v));
  return (
    <table className="w-full text-left">
      <thead className="text-xs text-text-subtle">
        <tr>
          <th className="font-normal" />
          <th className="font-normal">{t("Actuel")}</th>
          <th className="font-normal">{t("Cible")}</th>
          <th className="font-normal">{t("Écart")}</th>
        </tr>
      </thead>
      <tbody>
        {shown.map((r) => {
          const gap = r.pct
            ? r.a !== null && r.b !== null
              ? r.b - r.a === 0
                ? "="
                : `${r.b > r.a ? "+" : "−"}${Math.abs(Math.round(r.b - r.a))}`
              : null
            : percentGap(r.a, r.b);
          const behind = r.a !== null && r.b !== null && r.b > r.a;
          return (
            <tr key={r.label} className="border-t border-ink-800">
              <td className="py-1 text-text-muted">{t(r.label)}</td>
              <td className="py-1 font-mono">{fmt(r.a, r.pct)}</td>
              <td className="py-1 font-mono">{fmt(r.b, r.pct)}</td>
              <td className={`py-1 font-mono ${behind ? "text-signal-warn" : "text-text-subtle"}`}>{gap ?? ""}</td>
            </tr>
          );
        })}
      </tbody>
    </table>
  );
}
