import { StatePanel, t } from "@augur/ui";
import { Fragment, useCallback, useEffect, useState } from "react";
import {
  commands,
  isAppError,
  isTauri,
  on,
  type LedgerSessionRow,
  type LedgerStatus,
  type LedgerStrategy,
} from "../bridge";
import { shortTime } from "./measures";
import { describeStrategy, formatDuration, formatRate, parseTags, shortDateTime, timeShares } from "./ledger";

const HISTORY_LIMIT = 20;
const EMPTY: LedgerStrategy = { waystoneTier: null, tablets: [], mechanics: [], note: "" };
const btn = "rounded-chip px-3 py-1.5 text-sm font-semibold";
const input =
  "rounded-chip border border-ink-700 bg-ink-950 px-2 py-1 text-xs text-text-primary placeholder:text-text-subtle";

function Stat({ label, value }: { label: string; value: string }) {
  return (
    <div className="rounded-chip border border-ink-700 bg-ink-950 px-3 py-2">
      <p className="text-xs text-text-subtle">{label}</p>
      <p className="font-mono text-sm text-text-primary">{value}</p>
    </div>
  );
}

/** Saisie de la stratégie (session en cours ou session de l'historique). */
function StrategyForm({ value, onSave }: { value: LedgerStrategy; onSave: (s: LedgerStrategy) => Promise<boolean> }) {
  const [tier, setTier] = useState(value.waystoneTier ? String(value.waystoneTier) : "");
  const [mechanics, setMechanics] = useState(value.mechanics.join(", "));
  const [tablets, setTablets] = useState(value.tablets.join(", "));
  const [note, setNote] = useState(value.note);
  const [saved, setSaved] = useState(false);

  async function save() {
    setSaved(false);
    const ok = await onSave({
      waystoneTier: tier ? Number(tier) : null,
      mechanics: parseTags(mechanics),
      tablets: parseTags(tablets),
      note: note.trim(),
    });
    if (!ok) return;
    setSaved(true);
    setTimeout(() => setSaved(false), 3_000);
  }

  return (
    <div className="grid grid-cols-[auto_1fr_1fr] items-end gap-2">
      <label className="flex flex-col gap-1 text-xs text-text-subtle">
        Waystone
        <select value={tier} onChange={(e) => setTier(e.target.value)} className={input}>
          <option value="">–</option>
          {Array.from({ length: 16 }, (_, i) => i + 1).map((n) => (
            <option key={n} value={n}>
              T{n}
            </option>
          ))}
        </select>
      </label>
      <label className="flex flex-col gap-1 text-xs text-text-subtle">
        {t("Mécaniques ciblées")}
        <input value={mechanics} onChange={(e) => setMechanics(e.target.value)} placeholder="Breach, Ritual…" className={input} />
      </label>
      <label className="flex flex-col gap-1 text-xs text-text-subtle">
        {t("Tablettes de précurseur")}
        <input value={tablets} onChange={(e) => setTablets(e.target.value)} placeholder={t("Séparées par des virgules")} className={input} />
      </label>
      <label className="col-span-2 flex flex-col gap-1 text-xs text-text-subtle">
        {t("Note")}
        <input value={note} onChange={(e) => setNote(e.target.value)} placeholder={t("Atlas, build, contexte…")} className={input} />
      </label>
      <div className="flex items-center gap-2">
        <button
          type="button"
          onClick={() => void save()}
          className={`${btn} border border-ink-600 text-text-primary hover:bg-ink-800`}
        >
          {t("Enregistrer l'étiquette")}
        </button>
        {saved && <span className="text-xs text-signal-gain">{t("Enregistrée.")}</span>}
      </div>
    </div>
  );
}

/**
 * Atlas Ledger : session de farm suivie dans Client.txt (maps jouées, temps
 * par map, rythme) et historique local des sessions, étiquetées par stratégie.
 */
export function LedgerCard() {
  const [status, setStatus] = useState<LedgerStatus | null>(null);
  const [history, setHistory] = useState<LedgerSessionRow[]>([]);
  const [editing, setEditing] = useState<number | null>(null);
  const [confirmDelete, setConfirmDelete] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);

  const refreshHistory = useCallback(() => {
    void commands
      .listLedgerSessions(HISTORY_LIMIT)
      .then(setHistory)
      .catch((e: unknown) => setError(isAppError(e) ? e.message : String(e)));
  }, []);

  useEffect(() => {
    if (!isTauri()) return;
    void commands
      .getLedgerStatus()
      .then(setStatus)
      .catch((e: unknown) => setError(isAppError(e) ? e.message : String(e)));
    refreshHistory();
    const unlisten = on.ledgerSession(setStatus);
    return () => void unlisten.then((f) => f());
  }, [refreshHistory]);

  const active = status?.active ?? false;

  // Les durées avancent même sans changement de zone.
  useEffect(() => {
    if (!active) return;
    const timer = setInterval(() => {
      void commands.getLedgerStatus().then(setStatus).catch(() => undefined);
    }, 5_000);
    return () => clearInterval(timer);
  }, [active]);

  async function run(action: () => Promise<LedgerStatus | void>): Promise<boolean> {
    setError(null);
    if (!isTauri()) {
      setError(t("Atlas Ledger fonctionne dans l'application."));
      return false;
    }
    try {
      const next = await action();
      if (next) setStatus(next);
      return true;
    } catch (err) {
      setError(isAppError(err) ? err.message : String(err));
      return false;
    }
  }

  async function stop() {
    await run(commands.stopLedgerSession);
    refreshHistory();
  }

  async function remove(id: number) {
    setConfirmDelete(null);
    await run(() => commands.deleteLedgerSession(id));
    refreshHistory();
  }

  const summary = status?.summary ?? null;
  const shares = summary ? timeShares(summary.temps) : null;

  return (
    <div className="space-y-4 text-sm">
      {active && status ? (
        <div className="space-y-3">
          <p className="flex items-center gap-2">
            <span className="inline-block size-2 animate-pulse rounded-full bg-signal-gain" aria-hidden />
            {t("Session depuis {heure}", { heure: shortTime(status.startedAt) })}
            {summary?.zoneCourante && (
              <span className="text-text-subtle">· {t("zone actuelle : {zone}", { zone: summary.zoneCourante })}</span>
            )}
          </p>
          <div className="grid grid-cols-4 gap-2">
            <Stat label="Maps" value={String(summary?.maps.length ?? 0)} />
            <Stat label={t("Rythme")} value={formatRate(summary?.mapsParHeure)} />
            <Stat label={t("Durée moyenne d'une map")} value={formatDuration(summary?.dureeMoyenneMap)} />
            <Stat
              label={t("Temps en map / hideout / ville")}
              value={shares ? `${shares.map} / ${shares.hideout} / ${shares.ville} %` : "–"}
            />
          </div>

          <StrategyForm
            key={`courante-${status.startedAt}`}
            value={status.strategy}
            onSave={(s) => run(() => commands.setLedgerStrategy(null, s))}
          />

          {summary && summary.maps.length > 0 && (
            <table className="w-full text-left text-xs">
              <thead className="text-text-subtle">
                <tr>
                  <th className="py-1 font-normal">Map</th>
                  <th className="py-1 font-normal">{t("Niveau")}</th>
                  <th className="py-1 font-normal">{t("Durée")}</th>
                  <th className="py-1 font-normal">{t("Entrées")}</th>
                </tr>
              </thead>
              <tbody>
                {[...summary.maps].reverse().map((m) => (
                  <tr key={`${m.areaId}-${m.graine}-${m.debut}`} className="border-t border-ink-800">
                    <td className="py-1 text-text-primary">{m.nom ?? m.areaId}</td>
                    <td className="py-1 font-mono">{m.niveau}</td>
                    <td className="py-1 font-mono">{formatDuration(m.dureeActive)}</td>
                    <td className="py-1 font-mono">{m.entrees}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}

          <button type="button" onClick={() => void stop()} className={`${btn} bg-accent text-accent-ink hover:bg-accent-strong`}>
            {t("Arrêter et enregistrer")}
          </button>
        </div>
      ) : (
        <div className="space-y-3">
          <p className="text-text-muted">
            {t("Pendant la session, Augur lit Client.txt pour compter les maps, le temps passé dans chacune et ton rythme en maps par heure. Étiquette ta stratégie pour comparer tes sessions.")}
          </p>
          <button
            type="button"
            onClick={() => void run(commands.startLedgerSession)}
            className={`${btn} bg-accent text-accent-ink hover:bg-accent-strong`}
          >
            {t("Démarrer une session de farm")}
          </button>
        </div>
      )}

      {history.length > 0 && (
        <div className="space-y-2">
          <h3 className="text-xs font-semibold uppercase tracking-wider text-text-subtle">{t("Historique")}</h3>
          <table className="w-full text-left text-xs">
            <thead className="text-text-subtle">
              <tr>
                <th className="py-1 font-normal">{t("Début")}</th>
                <th className="py-1 font-normal">{t("Stratégie")}</th>
                <th className="py-1 font-normal">Maps</th>
                <th className="py-1 font-normal">{t("Durée")}</th>
                <th className="py-1 font-normal">{t("Rythme")}</th>
                <th className="py-1 font-normal">{t("Moyenne")}</th>
                <th className="py-1" />
              </tr>
            </thead>
            <tbody>
              {history.map((row) => (
                <Fragment key={row.id}>
                  <tr className="border-t border-ink-800">
                    <td className="py-1 font-mono">{shortDateTime(row.startedAt)}</td>
                    <td className="py-1 text-text-primary">{describeStrategy(row.strategy)}</td>
                    <td className="py-1 font-mono">{row.maps}</td>
                    <td className="py-1 font-mono">{formatDuration(row.totalSecs)}</td>
                    <td className="py-1 font-mono">{formatRate(row.mapsPerHour)}</td>
                    <td className="py-1 font-mono">{formatDuration(row.avgMapSecs)}</td>
                    <td className="py-1 text-right whitespace-nowrap">
                      <button
                        type="button"
                        onClick={() => setEditing(editing === row.id ? null : row.id)}
                        className="text-text-subtle hover:text-text-primary"
                      >
                        {t("Étiqueter")}
                      </button>{" "}
                      ·{" "}
                      {confirmDelete === row.id ? (
                        <button type="button" onClick={() => void remove(row.id)} className="text-signal-loss">
                          {t("Confirmer")}
                        </button>
                      ) : (
                        <button
                          type="button"
                          onClick={() => setConfirmDelete(row.id)}
                          className="text-text-subtle hover:text-text-primary"
                        >
                          {t("Supprimer")}
                        </button>
                      )}
                    </td>
                  </tr>
                  {editing === row.id && (
                    <tr>
                      <td colSpan={7} className="py-2">
                        <StrategyForm
                          value={row.strategy ?? EMPTY}
                          onSave={async (s) => {
                            const ok = await run(() => commands.setLedgerStrategy(row.id, s));
                            refreshHistory();
                            return ok;
                          }}
                        />
                      </td>
                    </tr>
                  )}
                </Fragment>
              ))}
            </tbody>
          </table>
        </div>
      )}

      <p className="text-xs text-text-subtle">
        {t("Valeur du butin : à venir, l'API des réserves n'est pas ouverte pour PoE 2. Rien n'est envoyé : l'historique reste sur ce PC.")}
      </p>
      {status?.storageError && (
        <StatePanel icon="alert" title={t("Historique")} variant="warn">
          {t(status.storageError)}
        </StatePanel>
      )}
      {error && (
        <StatePanel icon="alert" title="Atlas Ledger" variant="warn">
          {t(error)}
        </StatePanel>
      )}
    </div>
  );
}
