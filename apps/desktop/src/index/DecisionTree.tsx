import { nt, t } from "@augur/ui";
import { useEffect, useMemo, useRef, useState } from "react";
import type { ForgeActionNode, ForgePlan, ForgeTerminalNode } from "../bridge";
import { useCout } from "./devise";
import { arbre, decrireEtat, formatCount, formatPercent, libelleCourt, type NoeudArbre } from "./forge";

const L = 210;
const H = 76;
const PAS_X = 290;
const PAS_Y = 96;
const MARGE = 16;

const ZOOM_MIN = 0.3;
const ZOOM_MAX = 1.5;
const borner = (z: number) => Math.round(Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, z)) * 100) / 100;

const x = (n: NoeudArbre) => MARGE + n.col * PAS_X;
const y = (n: NoeudArbre) => MARGE + n.row * PAS_Y;

/**
 * Arbre de décision du plan (repris de l'ancienne appli de craft de Max) : une colonne par étape
 * depuis la base neuve, flèches vertes quand l'objet progresse, rouges pointillées quand il recule.
 */
export function DecisionTree({
  plan,
  formatCout,
  decrire,
}: {
  plan: ForgePlan;
  /** Format des montants (Forge PoE 1 : Chaos ou Divine) ; par défaut la monnaie choisie en PoE 2. */
  formatCout?: (v: number | null | undefined) => string;
  /** Description d'une case (Forge PoE 1 : avec le metamod) ; par défaut l'état PoE 2. */
  decrire?: (n: ForgeActionNode | ForgeTerminalNode) => string;
}) {
  const coutPoe2 = useCout();
  const cout = formatCout ?? coutPoe2;
  const [retours, setRetours] = useState(false);
  const [zoom, setZoom] = useState(1);
  const [pleinEcran, setPleinEcran] = useState(false);
  const zone = useRef<HTMLDivElement>(null);
  const zoomCourant = useRef(zoom);
  zoomCourant.current = zoom;
  const glisse = useRef<{ x: number; y: number; sx: number; sy: number } | null>(null);
  const arb = useMemo(() => arbre(plan), [plan]);
  const labels = plan.goal.map((g) => libelleCourt(g.label));
  const pos = new Map(arb.noeuds.map((n) => [n.id, n]));
  const etat = (n: ForgeActionNode | ForgeTerminalNode) => (decrire ? decrire(n) : decrireEtat(n.state, labels));
  const largeur = MARGE * 2 + (arb.colonnes - 1) * PAS_X + L;
  const hauteur = MARGE * 2 + (arb.lignes - 1) * PAS_Y + H + (retours ? 40 : 0);

  // Échap quitte le plein écran (capturé avant les autres raccourcis de la fenêtre).
  useEffect(() => {
    if (!pleinEcran) return;
    const touche = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        setPleinEcran(false);
      }
    };
    window.addEventListener("keydown", touche, true);
    return () => window.removeEventListener("keydown", touche, true);
  }, [pleinEcran]);

  // Ctrl + molette : zoom autour du curseur (la molette seule fait défiler).
  useEffect(() => {
    const el = zone.current;
    if (!el) return;
    const molette = (e: WheelEvent) => {
      if (!e.ctrlKey) return;
      e.preventDefault();
      const r = el.getBoundingClientRect();
      const cx = e.clientX - r.left;
      const cy = e.clientY - r.top;
      const z = zoomCourant.current;
      const nz = borner(z * (e.deltaY < 0 ? 1.1 : 1 / 1.1));
      if (nz === z) return;
      const k = nz / z;
      zoomCourant.current = nz;
      setZoom(nz);
      requestAnimationFrame(() => {
        el.scrollLeft = (el.scrollLeft + cx) * k - cx;
        el.scrollTop = (el.scrollTop + cy) * k - cy;
      });
    };
    el.addEventListener("wheel", molette, { passive: false });
    return () => el.removeEventListener("wheel", molette);
  }, []);

  /** Zoom qui fait tenir tout l'arbre dans la zone visible. */
  const ajuster = () => {
    const el = zone.current;
    if (!el) return;
    setZoom(borner(Math.min((el.clientWidth - 2) / largeur, (el.clientHeight - 2) / hauteur, 1)));
    el.scrollTo({ left: 0, top: 0 });
  };

  // En entrant ou sortant du plein écran, l'arbre se recale sur la nouvelle taille de la zone.
  useEffect(() => {
    if (pleinEcran) requestAnimationFrame(ajuster);
    else setZoom(1);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [pleinEcran]);

  const bouton = "rounded-chip border border-ink-600 px-2 py-0.5 text-text-primary hover:bg-ink-800";

  return (
    <div className={pleinEcran ? "fixed inset-0 z-50 flex flex-col gap-2 bg-ink-950 p-4" : "space-y-2"}>
      <div className="flex flex-wrap items-center gap-4 text-xs text-text-subtle">
        <span className="flex items-center gap-1.5">
          <svg width="22" height="6" aria-hidden>
            <line x1="0" y1="3" x2="22" y2="3" stroke="var(--color-signal-gain)" strokeWidth="2" />
          </svg>
          {t("progrès")}
        </span>
        <span className="flex items-center gap-1.5">
          <svg width="22" height="6" aria-hidden>
            <line x1="0" y1="3" x2="22" y2="3" stroke="var(--color-signal-loss)" strokeWidth="2" strokeDasharray="4 3" />
          </svg>
          {t("recul")}
        </span>
        <label className="flex items-center gap-1.5">
          <input
            type="checkbox"
            checked={retours}
            onChange={(e) => setRetours(e.target.checked)}
            className="accent-[var(--color-accent)]"
          />
          {t("retours en arrière")}
        </label>
        <span className="ml-auto flex items-center gap-1">
          {[
            ["−", () => setZoom((z) => borner(z - 0.1)), nt("Dézoomer")],
            [`${Math.round(zoom * 100)} %`, () => setZoom(1), nt("Taille réelle")],
            ["+", () => setZoom((z) => borner(z + 0.1)), nt("Zoomer")],
          ].map(([txt, f, aide], i) => (
            <button key={i} type="button" onClick={f as () => void} aria-label={t(aide as string)} title={t(aide as string)} className={bouton}>
              {txt as string}
            </button>
          ))}
          <button type="button" onClick={ajuster} title={t("Faire tenir tout l'arbre dans la zone")} className={bouton}>
            {t("Ajuster")}
          </button>
          <button
            type="button"
            onClick={() => setPleinEcran((v) => !v)}
            title={pleinEcran ? t("Quitter le plein écran (Échap)") : t("Afficher l'arbre sur toute la fenêtre")}
            className={`${bouton} ${pleinEcran ? "border-accent text-accent" : ""}`}
          >
            {pleinEcran ? t("Quitter le plein écran") : t("Plein écran")}
          </button>
        </span>
      </div>

      <div
        ref={zone}
        className={`overflow-auto rounded-panel border border-ink-700 bg-ink-950 cursor-grab active:cursor-grabbing select-none ${
          pleinEcran ? "min-h-0 flex-1" : "max-h-[560px]"
        }`}
        onPointerDown={(e) => {
          if (e.button !== 0) return;
          const el = e.currentTarget;
          glisse.current = { x: e.clientX, y: e.clientY, sx: el.scrollLeft, sy: el.scrollTop };
          el.setPointerCapture(e.pointerId);
        }}
        onPointerMove={(e) => {
          const g = glisse.current;
          if (!g) return;
          e.currentTarget.scrollLeft = g.sx - (e.clientX - g.x);
          e.currentTarget.scrollTop = g.sy - (e.clientY - g.y);
        }}
        onPointerUp={() => (glisse.current = null)}
        onPointerCancel={() => (glisse.current = null)}
      >
        <div style={{ width: largeur * zoom, height: hauteur * zoom }}>
          <div className="relative origin-top-left" style={{ width: largeur, height: hauteur, transform: `scale(${zoom})` }}>
            <svg width={largeur} height={hauteur} className="absolute inset-0" aria-hidden>
              <defs>
                {(["gain", "loss"] as const).map((c) => (
                  <marker key={c} id={`fleche-${c}`} viewBox="0 0 8 8" refX="7" refY="4" markerWidth="7" markerHeight="7" orient="auto">
                    <path d="M0,0 L8,4 L0,8 z" fill={`var(--color-signal-${c})`} />
                  </marker>
                ))}
              </defs>
              {arb.liens
                .filter((l) => retours || !l.retour)
                .map((l) => {
                  const a = pos.get(l.de)!;
                  const b = pos.get(l.vers)!;
                  const c = l.kind === "success" ? "gain" : "loss";
                  let d: string;
                  let lx: number;
                  let ly: number;
                  if (l.retour) {
                    // Arc sous l'arbre, de la sortie du nœud vers l'entrée de l'état déjà placé.
                    const x1 = x(a) + L / 2;
                    const x2 = x(b) + L / 2;
                    const bas = MARGE + (arb.lignes - 1) * PAS_Y + H + 30;
                    d = `M${x1},${y(a) + H} C${x1},${bas} ${x2},${bas} ${x2},${y(b) + H}`;
                    lx = (x1 + x2) / 2;
                    ly = bas - 8;
                  } else {
                    const x1 = x(a) + L;
                    const y1 = y(a) + H / 2;
                    const x2 = x(b);
                    const y2 = y(b) + H / 2;
                    const m = (x1 + x2) / 2;
                    d = `M${x1},${y1} C${m},${y1} ${m},${y2} ${x2 - 2},${y2}`;
                    // Probabilité près de l'arrivée : les cases cibles sont espacées, les libellés ne se chevauchent pas.
                    lx = x2 - 26;
                    ly = y2 - 6;
                  }
                  return (
                    <g key={`${l.de}>${l.vers}`}>
                      <path
                        d={d}
                        fill="none"
                        stroke={`var(--color-signal-${c})`}
                        strokeWidth={1.5}
                        strokeDasharray={c === "loss" ? "5 4" : undefined}
                        opacity={l.retour ? 0.6 : 0.9}
                        markerEnd={`url(#fleche-${c})`}
                      />
                      <text
                        x={lx}
                        y={ly}
                        textAnchor="middle"
                        fontSize="10"
                        fill="var(--color-text-muted)"
                        stroke="var(--color-ink-950)"
                        strokeWidth={3}
                        paintOrder="stroke"
                      >
                        {formatPercent(l.p)}
                      </text>
                    </g>
                  );
                })}
            </svg>

            {arb.noeuds.map((n) => {
              const but = n.node.kind === "terminal";
              const racine = n.id === plan.rootId;
              const autres = arb.autres[n.id];
              return (
                <div
                  key={n.id}
                  className={`absolute flex flex-col overflow-hidden rounded-chip border px-2 py-1.5 text-[11px] leading-tight ${
                    but
                      ? "border-signal-gain bg-ink-900 text-signal-gain"
                      : racine
                        ? "border-accent bg-ink-850"
                        : "border-ink-600 bg-ink-900"
                  }`}
                  style={{ left: x(n), top: y(n), width: L, height: H }}
                  title={etat(n.node)}
                >
                  {n.node.kind === "terminal" ? (
                    <>
                      <span className="font-semibold">{t("Objectif atteint")}</span>
                      <span className="text-text-subtle">{t("{n} fois par craft en moyenne", { n: formatCount(n.node.expectedVisits) })}</span>
                    </>
                  ) : (
                    <>
                      <span className="flex items-baseline gap-1">
                        <span className="min-w-0 flex-1 truncate font-semibold text-text-primary">
                          {n.node.action.isAbandon ? t("Abandonner l'objet") : t(n.node.action.label)}
                        </span>
                        {n.node.repeat && n.node.repeat.expectedAttempts > 1.05 && (
                          <span className="font-mono text-text-subtle">~{formatCount(n.node.repeat.expectedAttempts)}×</span>
                        )}
                      </span>
                      <span className="truncate text-text-muted">{etat(n.node)}</span>
                      <span className="mt-auto flex justify-between text-text-subtle">
                        <span>
                          {t("reste")} <span className="font-mono text-text-primary">{cout(n.node.costToGo)}</span>
                        </span>
                        {autres && (
                          <span title={t("{n} résultat(s) plus rare(s) non dessiné(s)", { n: autres.n })}>
                            +{autres.n} ({formatPercent(autres.p)})
                          </span>
                        )}
                      </span>
                    </>
                  )}
                </div>
              );
            })}
          </div>
        </div>
      </div>
      <p className="text-[11px] text-text-subtle">
        {t("Chaque case est un état de l'objet et la monnaie à utiliser ; « reste » est le coût espéré pour finir depuis cet état. Les résultats les plus rares sont regroupés (+N) ; survole une case pour l'état complet.")}{" "}
        {t("Glisse pour te déplacer, Ctrl + molette pour zoomer.")}
      </p>
    </div>
  );
}
