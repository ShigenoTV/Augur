import "@augur/ui/styles.css";
import { t, useLangue } from "@augur/ui";
import { StrictMode, useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import { commands, isTauri, on, suivreLangue, type LedgerStatus, type XpStatus } from "../bridge";
import { xpSegment } from "../index/xp";
import { segments } from "./bandeau";

/** Relecture du bilan (maps, rythme) même sans changement de zone. */
const REFRESH_MS = 10_000;

const APERCU: LedgerStatus = {
  active: true,
  startedAt: new Date(Date.now() - 4_520_000).toISOString(),
  strategy: { waystoneTier: null, tablets: [], mechanics: [], note: "" },
  summary: null,
  lastSavedId: null,
  storageError: null,
};

/**
 * Bandeau Atlas Ledger : une ligne fine en haut de l'écran pendant une session. La fenêtre laisse
 * passer les clics ; le cœur Rust l'affiche seulement en jeu, pendant une session, option active.
 */
function Bandeau() {
  useLangue();
  const [status, setStatus] = useState<LedgerStatus | null>(isTauri() ? null : APERCU);
  const [now, setNow] = useState(() => Date.now());
  const active = status?.active ?? false;
  // Suivi d'XP (Client.txt) : une case de plus quand le multiplicateur est connu.
  const [xp, setXp] = useState<XpStatus | null>(null);
  useEffect(() => {
    if (!isTauri()) return;
    void commands.getXpStatus().then(setXp).catch(() => undefined);
    const unlisten = on.xpChanged(setXp);
    return () => void unlisten.then((f) => f());
  }, []);

  useEffect(() => {
    if (!isTauri()) return;
    void commands.getLedgerStatus().then(setStatus).catch(() => undefined);
    const unlisten = on.ledgerSession(setStatus);
    return () => void unlisten.then((f) => f());
  }, []);

  useEffect(() => {
    if (!active) return;
    const tick = setInterval(() => setNow(Date.now()), 1_000);
    const refresh = isTauri()
      ? setInterval(() => void commands.getLedgerStatus().then(setStatus).catch(() => undefined), REFRESH_MS)
      : undefined;
    return () => {
      clearInterval(tick);
      if (refresh) clearInterval(refresh);
    };
  }, [active]);

  const base = segments(status, now);
  if (base.length === 0) return null;
  const x = xpSegment(xp);
  const items = x ? [...base, x] : base;

  return (
    <div className="flex h-screen items-start justify-center pt-0.5">
      <div className="flex items-center gap-3 rounded-full border border-ink-700 bg-ink-950/85 px-3 py-1 text-xs leading-none text-text-primary shadow-lg">
        <span className="flex items-center gap-1.5 text-text-subtle">
          <span className="inline-block size-1.5 animate-pulse rounded-full bg-signal-gain" aria-hidden />
          Ledger
        </span>
        {items.map((s) => (
          <span key={s.label} className="flex items-baseline gap-1">
            <span className="text-2xs text-text-subtle">{t(s.label)}</span>
            <span className="font-mono tabular-nums">{s.value}</span>
          </span>
        ))}
      </div>
    </div>
  );
}

suivreLangue();

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <Bandeau />
  </StrictMode>,
);
