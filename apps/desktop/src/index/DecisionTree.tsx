import { nt, t } from "@augur/ui";
import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import type { ForgeActionNode, ForgeItemSummary, ForgePlan, ForgeTerminalNode } from "../bridge";
import {
  ABANDON,
  BUT,
  cheminVers,
  etiquettes,
  graphe,
  ligne,
  noeudDe,
  passages,
  pastille,
  question,
  tableau,
  useVueArbre,
  type Etiquette,
  type Graphe,
  type VueArbre,
} from "./arbreForge";
import { useCout } from "./devise";
import { decrireEtat, formatCount, formatPercent, nomsVoulus } from "./forge";

const L = 224;
const H = 112;
const PAS_X = 286;
const PAS_Y = 134;
const MARGE = 18;

const ZOOM_MIN = 0.3;
const ZOOM_MAX = 2;
const borner = (z: number) => Math.round(Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, z)) * 100) / 100;

/** Seuils du filtre « Cacher sous » (part de chance d'une sortie). */
const SEUILS = [0, 0.01, 0.02, 0.05, 0.1];

type Noeud = ForgeActionNode | ForgeTerminalNode;
type Contexte = {
  plan: ForgePlan;
  /** Noms des voulus dans un état (la nature exigée n'est écrite que si l'objet la porte). */
  labels: (s: ForgeItemSummary) => string[];
  cout: (v: number | null | undefined) => string;
  etat: (n: Noeud) => string;
  depuisObjet: boolean;
  /** Ouvre le trade sur la base neuve du plan (absent : pas de bouton). */
  acheter?: () => void;
};

/** Case où l'on repart d'une base neuve (PoE 2 : abandon ; PoE 1 : « Nouvelle base (…) »). */
export function repartDUneBase(n: Noeud | null | undefined): boolean {
  return n?.kind === "action" && (n.action.isAbandon || n.action.label.startsWith("Nouvelle base"));
}

/**
 * Plan de la Forge (PoE 2 et PoE 1), en deux affichages au choix (Réglages ou boutons en haut) :
 * « Ligne », le chemin recommandé en ligne droite avec les ratés sous chaque étape, et « Arbre »,
 * toutes les situations avec les abandons et l'objectif fusionnés en une case chacun.
 */
export function DecisionTree({
  plan,
  formatCout,
  decrire,
  depuisObjet = false,
  acheterBase,
}: {
  plan: ForgePlan;
  /** Format des montants (Forge PoE 1 : Chaos ou Divine) ; par défaut la monnaie choisie en PoE 2. */
  formatCout?: (v: number | null | undefined) => string;
  /** Description d'une case (Forge PoE 1 : avec le metamod) ; par défaut l'état PoE 2. */
  decrire?: (n: ForgeActionNode | ForgeTerminalNode) => string;
  /** Le plan repart de l'objet copié (Ctrl+Alt+C) : la première case est « Tu es ici ». */
  depuisObjet?: boolean;
  /** Ouvre le site de trade sur la base neuve du plan : bouton « Acheter la base » sur les cases où l'on repart d'une base. */
  acheterBase?: () => Promise<unknown>;
}) {
  const coutPoe2 = useCout();
  const [erreurAchat, setErreurAchat] = useState<string | null>(null);
  const [vue, setVue] = useVueArbre();
  const [seuil, setSeuil] = useState(0.05);
  const labels = useMemo(() => (s: ForgeItemSummary) => nomsVoulus(plan.goal, s), [plan]);
  const ctx: Contexte = {
    plan,
    labels,
    cout: formatCout ?? coutPoe2,
    etat: (n) => (decrire ? decrire(n) : decrireEtat(n.state, labels(n.state))),
    depuisObjet,
    acheter: acheterBase
      ? () => {
          setErreurAchat(null);
          acheterBase().catch((e) => setErreurAchat(e instanceof Error ? e.message : String(e)));
        }
      : undefined,
  };

  const bouton = "rounded-chip border border-ink-600 px-2 py-0.5 text-text-primary hover:bg-ink-800";

  return (
    <div className="space-y-2">
      <div className="flex flex-wrap items-center gap-3 text-xs text-text-subtle">
        <span role="radiogroup" aria-label={t("Affichage du plan")} className="flex overflow-hidden rounded-chip border border-ink-600">
          {(
            [
              ["ligne", nt("Ligne"), nt("Le chemin recommandé en ligne droite, les ratés sous chaque étape")],
              ["arbre", nt("Arbre"), nt("Toutes les situations, abandons et objectif fusionnés")],
              ["organigramme", nt("Organigramme"), nt("Une monnaie, puis une question sur l'objet : Oui continue à droite, Non dit quoi faire")],
              ["tableau", nt("Tableau"), nt("Une ligne par situation de l'objet : quoi utiliser, chance d'avancer, coût restant")],
            ] as [VueArbre, string, string][]
          ).map(([id, nom, aide]) => (
            <button
              key={id}
              type="button"
              role="radio"
              aria-checked={vue === id}
              title={t(aide)}
              onClick={() => setVue(id)}
              className={`px-2.5 py-0.5 ${vue === id ? "bg-accent text-accent-ink" : "text-text-primary hover:bg-ink-800"}`}
            >
              {t(nom)}
            </button>
          ))}
        </span>
        <label className={`flex items-center gap-1.5 ${vue === "tableau" ? "hidden" : ""}`} title={t("Les sorties plus rares sont regroupées (+N)")}>
          {t("Cacher sous")}
          <select
            value={seuil}
            onChange={(e) => setSeuil(Number(e.target.value))}
            className="rounded-chip border border-ink-600 bg-ink-900 px-1 py-0.5 text-text-primary"
          >
            {SEUILS.map((s) => (
              <option key={s} value={s}>
                {s === 0 ? t("rien") : formatPercent(s)}
              </option>
            ))}
          </select>
        </label>
        <Legende />
        {Object.values(plan.nodes).some(repartDUneBase) && <AcheterBase ctx={ctx} neuve />}
        <span className="ml-auto">
          {t("Coût espéré")} <b className="font-mono text-text-primary">{ctx.cout(plan.nodes[plan.rootId]?.costToGo)}</b>
        </span>
      </div>
      {erreurAchat && <p className="text-xs text-signal-loss">{erreurAchat}</p>}
      {vue === "ligne" && <VueLigne ctx={ctx} seuil={seuil} bouton={bouton} />}
      {vue === "arbre" && <VueGraphe ctx={ctx} seuil={seuil} bouton={bouton} />}
      {vue === "organigramme" && <VueOrganigramme ctx={ctx} seuil={seuil} bouton={bouton} />}
      {vue === "tableau" && <VueTableau ctx={ctx} />}
    </div>
  );
}

function Legende() {
  return (
    <>
      <span className="flex items-center gap-1.5">
        <svg width="22" height="6" aria-hidden>
          <line x1="0" y1="3" x2="22" y2="3" stroke="var(--color-signal-gain)" strokeWidth="3" />
        </svg>
        {t("progrès")}
      </span>
      <span className="flex items-center gap-1.5">
        <svg width="22" height="6" aria-hidden>
          <line x1="0" y1="3" x2="22" y2="3" stroke="var(--color-signal-loss)" strokeWidth="2" strokeDasharray="4 3" />
        </svg>
        {t("recul")}
      </span>
      <span className="text-signal-loss">✕ {t("abandon")}</span>
    </>
  );
}

// ---------------------------------------------------------------------------------------------
// Cases

function Pastille({ label, abandon, taille = 22 }: { label: string; abandon?: boolean; taille?: number }) {
  const p = abandon ? { abr: "✕", couleur: "var(--color-signal-loss)" } : pastille(label);
  return (
    <span
      aria-hidden
      className="inline-flex flex-none items-center justify-center rounded-full font-bold text-accent-ink"
      style={{ width: taille, height: taille, fontSize: taille * 0.46, background: p.couleur }}
    >
      {p.abr}
    </span>
  );
}

/**
 * Monnaie à utiliser dans une case, mise en évidence (encadré doré, pastille plus grande, prix par
 * essai) : c'est ce que le joueur cherche d'abord en lisant le plan.
 */
function Monnaie({ ctx, n, coin }: { ctx: Contexte; n: ForgeActionNode; coin?: ReactNode }) {
  return (
    <span className="flex items-center gap-2 rounded-chip border border-accent/60 bg-accent/10 px-2 py-1.5">
      <Pastille label={n.action.label} taille={26} />
      <span className="min-w-0 flex-1 leading-tight">
        <span className="block text-[13px] font-bold text-accent">{t(n.action.label)}</span>
        {n.action.unitCost > 0 && (
          <span className="block font-mono text-[10.5px] text-text-subtle">
            {t("{montant} par essai", { montant: ctx.cout(n.action.unitCost) })}
          </span>
        )}
      </span>
      {n.repeat && n.repeat.expectedAttempts > 1.05 && (
        <span className="font-mono font-semibold text-text-primary" title={t("Essais en moyenne sur cette étape")}>
          ~{formatCount(n.repeat.expectedAttempts)}×
        </span>
      )}
      {coin}
    </span>
  );
}

/** Bouton « Acheter la base » des cases où l'on repart d'une base neuve (sans sélectionner la case). */
function AcheterBase({ ctx, neuve = false }: { ctx: Contexte; neuve?: boolean }) {
  if (!ctx.acheter) return null;
  const acheter = ctx.acheter;
  return (
    <button
      type="button"
      data-acheter-base
      onPointerDown={(e) => e.stopPropagation()}
      onClick={(e) => {
        e.stopPropagation();
        acheter();
      }}
      title={t("Ouvre le site de trade sur la base neuve du plan, dans la ligue des Réglages.")}
      className="inline-flex flex-none items-center gap-1 whitespace-nowrap rounded-chip border border-accent/70 bg-accent/10 px-1.5 py-px text-[10.5px] font-semibold text-accent hover:bg-accent/20"
    >
      {neuve ? t("Acheter une base neuve") : t("Acheter la base")} ↗
    </button>
  );
}

/** Les mauvais mods tiennent dans une seule étiquette rouge (« 2 mauvais préfixes · 1 mauvais suffixe »). */
function regrouperMauvais(es: Etiquette[]): Etiquette[] {
  const mauvais = es.filter((e) => e.ton === "mauvais");
  if (mauvais.length < 2) return es;
  return [...es.filter((e) => e.ton !== "mauvais"), { texte: mauvais.map((e) => e.texte).join(" · "), ton: "mauvais" }];
}

function Etiquettes({ ctx, n }: { ctx: Contexte; n: Noeud }) {
  return (
    <span className="flex flex-wrap gap-1">
      {regrouperMauvais(etiquettes(n.state, ctx.labels(n.state), ctx.plan.goal.map((g) => g.slot))).map((e, i) => (
        <span
          key={i}
          className={`inline-flex items-start gap-1 rounded border px-1.5 text-[10.5px] leading-[16px] ${
            e.ton === "voulu"
              ? "border-signal-gain/40 bg-signal-gain/10 text-signal-gain"
              : e.ton === "mauvais"
                ? "border-signal-loss/40 bg-signal-loss/10 text-signal-loss"
                : "border-ink-600 bg-ink-800 text-text-muted"
          }`}
        >
          {e.cote && (
            <span
              className="mt-[2px] flex-none rounded-sm bg-current/15 px-[3px] font-mono text-[9px] font-bold leading-[12px] opacity-80"
              title={e.cote === "prefix" ? t("Préfixe") : t("Suffixe")}
            >
              {e.cote === "prefix" ? t("P") : t("S")}
            </span>
          )}
          <span>{e.texte}</span>
        </span>
      ))}
    </span>
  );
}

/** Contenu d'une case : monnaie à utiliser, état de l'objet, coût restant. */
function ContenuCase({
  ctx,
  id,
  pied,
  coin,
}: {
  ctx: Contexte;
  id: string;
  pied?: ReactNode;
  coin?: ReactNode;
}) {
  const n = noeudDe(ctx.plan, id);
  if (id === BUT || n?.kind === "terminal") {
    return (
      <>
        <span className="font-semibold text-signal-gain">✓ {t("Objectif atteint")}</span>
        <span className="text-text-muted">{t("{n} fois par craft en moyenne", { n: formatCount(passages(ctx.plan, BUT)) })}</span>
      </>
    );
  }
  if (!n || n.kind !== "action") return null;
  return (
    <>
      <Monnaie ctx={ctx} n={n} coin={coin} />
      <Etiquettes ctx={ctx} n={n} />
      <span className="mt-auto flex items-baseline justify-between gap-1 text-text-subtle">
        <span>{t("reste")}</span>
        {pied}
        {repartDUneBase(n) && <AcheterBase ctx={ctx} />}
        <span className="font-mono font-semibold text-text-primary">{ctx.cout(n.costToGo)}</span>
      </span>
    </>
  );
}

// ---------------------------------------------------------------------------------------------
// Zone zoomable (vues Ligne et Organigramme)

/**
 * Enveloppe une vue du plan : boutons −/%/+/Ajuster/Plein écran, Ctrl + molette pour zoomer
 * autour du curseur, glisser pour se déplacer. La taille naturelle du contenu est mesurée
 * (ResizeObserver) pour que le défilement suive le zoom.
 */
function ZoneZoom({ bouton, aide, children }: { bouton: string; aide: string; children: ReactNode }) {
  const [zoom, setZoom] = useState(1);
  const [pleinEcran, setPleinEcran] = useState(false);
  const [taille, setTaille] = useState({ w: 0, h: 0 });
  const zone = useRef<HTMLDivElement>(null);
  const contenu = useRef<HTMLDivElement>(null);
  const zoomCourant = useRef(zoom);
  zoomCourant.current = zoom;
  const glisse = useRef<{ x: number; y: number; sx: number; sy: number; bouge: boolean } | null>(null);

  useEffect(() => {
    const el = contenu.current;
    if (!el) return;
    const mesurer = () => setTaille({ w: el.offsetWidth, h: el.offsetHeight });
    mesurer();
    if (typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(mesurer);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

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

  const ajuster = () => {
    const el = zone.current;
    if (!el || !taille.w || !taille.h) return;
    const larg = el.clientWidth - 2;
    const haut = pleinEcran ? el.clientHeight - 2 : Number.POSITIVE_INFINITY;
    setZoom(borner(Math.min(larg / taille.w, haut / taille.h, 1)));
    el.scrollTo({ left: 0, top: 0 });
  };

  return (
    <div className={pleinEcran ? "fixed inset-0 z-50 flex flex-col gap-2 bg-ink-950 p-4" : "space-y-2"}>
      <div className="flex flex-wrap items-center gap-1 text-xs text-text-subtle">
        <span className="mr-auto">{t("Glisse pour te déplacer, Ctrl + molette pour zoomer.")}</span>
        {(
          [
            ["−", () => setZoom((z) => borner(z - 0.1)), nt("Dézoomer")],
            [`${Math.round(zoom * 100)} %`, () => setZoom(1), nt("Taille réelle")],
            ["+", () => setZoom((z) => borner(z + 0.1)), nt("Zoomer")],
          ] as [string, () => void, string][]
        ).map(([txt, f, a], i) => (
          <button key={i} type="button" onClick={f} aria-label={t(a)} title={t(a)} className={bouton}>
            {txt}
          </button>
        ))}
        <button type="button" onClick={ajuster} title={t("Faire tenir tout le plan dans la zone")} className={bouton}>
          {t("Ajuster")}
        </button>
        <button
          type="button"
          onClick={() => setPleinEcran((v) => !v)}
          title={pleinEcran ? t("Quitter le plein écran (Échap)") : t("Afficher le plan sur toute la fenêtre")}
          className={`${bouton} ${pleinEcran ? "border-accent text-accent" : ""}`}
        >
          {pleinEcran ? t("Quitter le plein écran") : t("Plein écran")}
        </button>
      </div>
      <div
        ref={zone}
        className={`overflow-auto rounded-panel border border-ink-700 bg-ink-950 cursor-grab active:cursor-grabbing select-none ${
          pleinEcran ? "min-h-0 flex-1" : "max-h-[640px]"
        }`}
        onPointerDown={(e) => {
          if (e.button !== 0 || (e.target as HTMLElement).closest("button, a, select, input")) return;
          const el = e.currentTarget;
          glisse.current = { x: e.clientX, y: e.clientY, sx: el.scrollLeft, sy: el.scrollTop, bouge: false };
        }}
        onPointerMove={(e) => {
          const gl = glisse.current;
          if (!gl) return;
          if (!gl.bouge && Math.hypot(e.clientX - gl.x, e.clientY - gl.y) < 4) return;
          if (!gl.bouge) e.currentTarget.setPointerCapture(e.pointerId);
          gl.bouge = true;
          e.currentTarget.scrollLeft = gl.sx - (e.clientX - gl.x);
          e.currentTarget.scrollTop = gl.sy - (e.clientY - gl.y);
        }}
        onPointerUp={() => (glisse.current = null)}
        onPointerCancel={() => (glisse.current = null)}
      >
        <div style={taille.w ? { width: taille.w * zoom, height: taille.h * zoom } : undefined}>
          <div
            ref={contenu}
            className="w-max origin-top-left px-4 pb-4 pt-3"
            style={{ transform: zoom === 1 ? undefined : `scale(${zoom})` }}
          >
            {children}
          </div>
        </div>
      </div>
      <p className="text-[11px] text-text-subtle">{aide}</p>
    </div>
  );
}

// ---------------------------------------------------------------------------------------------
// Vue « Ligne »

function VueLigne({ ctx, seuil, bouton }: { ctx: Contexte; seuil: number; bouton: string }) {
  const stations = useMemo(() => ligne(ctx.plan, seuil), [ctx.plan, seuil]);
  const LARG = 216;
  const ECART = 34;
  return (
    <ZoneZoom
      bouton={bouton}
      aide={t("Suis la ligne verte : la monnaie de chaque étape, la chance de passer à la suivante, et dessous ce qu'il faut faire si ça rate. « reste » est le coût espéré pour finir depuis cette étape.")}
    >
      <div className="flex" style={{ gap: ECART, width: stations.length * (LARG + ECART) }}>
        {stations.map((s, i) => {
          const premier = i === 0;
          const but = s.id === BUT;
          return (
            <div key={s.id} style={{ width: LARG }} className="flex-none">
              <div className="h-4 text-[11px] font-bold text-accent">
                {premier && (ctx.depuisObjet ? `▼ ${t("Tu es ici")}` : `▼ ${t("Départ")}`)}
              </div>
              {/* Rail : point de l'étape, trait vert jusqu'à la suivante, chance au-dessus. */}
              <div className="relative h-8">
                {s.pSuivante != null && (
                  <>
                    <span className="absolute left-1/2 top-[13px] h-1.5 rounded bg-signal-gain shadow-[0_0_10px_rgba(85,214,138,0.35)]" style={{ width: LARG + ECART }} />
                    <span
                      className="absolute top-[-6px] whitespace-nowrap rounded bg-ink-950 px-1 text-sm font-bold text-signal-gain"
                      style={{ left: LARG + ECART / 2 - 22 }}
                    >
                      {formatPercent(s.pSuivante)}
                    </span>
                  </>
                )}
                <span
                  className={`absolute left-1/2 top-[5px] h-[22px] w-[22px] -translate-x-1/2 rounded-full border-4 border-signal-gain ${but ? "bg-signal-gain" : "bg-ink-950"}`}
                />
              </div>
              <div
                className={`mt-2 flex min-h-[92px] flex-col gap-1.5 rounded-chip border px-2.5 py-2 text-xs ${
                  but
                    ? "border-signal-gain bg-signal-gain/10"
                    : premier
                      ? "border-accent bg-ink-850 shadow-[0_0_0_2px_rgba(224,176,97,0.2)]"
                      : "border-ink-600 bg-ink-900"
                }`}
                title={noeudDe(ctx.plan, s.id) ? ctx.etat(noeudDe(ctx.plan, s.id)!) : undefined}
              >
                <ContenuCase ctx={ctx} id={s.id} />
              </div>
              {(s.derivations.length > 0 || s.autres) && (
                <div className="mt-2 space-y-1.5 border-l-2 border-dashed border-signal-loss/70 pl-2.5 text-[11px] leading-snug">
                  {s.derivations.map((d) => (
                    <Derivation key={d.vers} ctx={ctx} vers={d.vers} p={d.p} kind={d.kind} />
                  ))}
                  {s.autres && (
                    <div className="text-text-subtle">
                      {t("+{n} cas plus rares ({p})", { n: s.autres.n, p: formatPercent(s.autres.p) })}
                    </div>
                  )}
                </div>
              )}
            </div>
          );
        })}
      </div>
    </ZoneZoom>
  );
}

function Derivation({ ctx, vers, p, kind }: { ctx: Contexte; vers: string; p: number; kind: "success" | "failure" }) {
  const n = noeudDe(ctx.plan, vers);
  const couleur = kind === "success" ? "text-signal-gain" : "text-signal-loss";
  let suite: string;
  if (vers === BUT) suite = t("Objectif atteint");
  else if (vers === ABANDON) suite = t("Abandonner l'objet");
  else suite = n?.kind === "action" ? t(n.action.label) : "";
  return (
    <div title={n && vers !== ABANDON ? ctx.etat(n) : undefined}>
      <span className={couleur}>
        {kind === "success" ? "↗" : "✕"} <b>{formatPercent(p)}</b>
        {n && vers !== BUT && vers !== ABANDON && <span className="text-text-muted"> · {ctx.etat(n)}</span>}
      </span>
      <div className="text-text-subtle">
        → {suite}
        {vers !== BUT && n && <span className="font-mono"> ({ctx.cout(n.costToGo)})</span>}
        {(vers === ABANDON || repartDUneBase(n)) && (
          <span className="ml-1.5 inline-block align-middle">
            <AcheterBase ctx={ctx} />
          </span>
        )}
      </div>
    </div>
  );
}

// ---------------------------------------------------------------------------------------------
// Vue « Organigramme »

function VueOrganigramme({ ctx, seuil, bouton }: { ctx: Contexte; seuil: number; bouton: string }) {
  const stations = useMemo(() => ligne(ctx.plan, seuil), [ctx.plan, seuil]);
  return (
    <ZoneZoom
      bouton={bouton}
      aide={t("Utilise la monnaie, puis réponds à la question : Oui, passe à la case de droite ; Non, suis ce qui est écrit dessous.")}
    >
      <div className="flex items-start">
        {stations.map((s, i) => {
          const premier = i === 0;
          const n = noeudDe(ctx.plan, s.id);
          if (s.id === BUT) {
            return (
              <div key={s.id} className="mt-[54px] flex-none rounded-chip border border-signal-gain bg-signal-gain/10 px-3 py-2 text-xs font-semibold text-signal-gain">
                ✓ {t("Objectif atteint")}
              </div>
            );
          }
          if (!n || n.kind !== "action") return null;
          const suivante = stations[i + 1]?.id;
          return (
            <div key={s.id} className="flex flex-none items-start">
              <div className="w-[190px] flex-none">
                <div className="h-4 text-[11px] font-bold text-accent">
                  {premier && (ctx.depuisObjet ? `▼ ${t("Tu es ici")}` : `▼ ${t("Départ")}`)}
                </div>
                <div
                  className={`mt-[26px] flex flex-col gap-1 rounded-chip border px-2.5 py-2 text-xs ${premier ? "border-accent bg-ink-850" : "border-signal-gain/70 bg-ink-900"}`}
                  title={ctx.etat(n)}
                >
                  <Monnaie ctx={ctx} n={n} />
                  <span className="flex items-baseline justify-between gap-1 text-text-subtle">
                    <span>{t("reste")}</span>
                    {repartDUneBase(n) && <AcheterBase ctx={ctx} />}
                    <b className="font-mono text-text-primary">{ctx.cout(n.costToGo)}</b>
                  </span>
                </div>
              </div>
              {suivante && (
                <>
                  <span className="mt-[66px] h-[3px] w-6 flex-none bg-signal-gain" />
                  <div className="w-[210px] flex-none">
                    {/* Losange de la question ; dessous, les cas « Non ». */}
                    <div className="relative mx-auto mt-[14px] h-[110px] w-[110px]">
                      <span className="absolute inset-[16px] rotate-45 rounded-md border-2 border-accent bg-ink-850" />
                      <span className="absolute inset-0 flex items-center justify-center px-5 text-center text-[11px] font-semibold leading-tight text-accent">
                        {question(ctx.plan, s.id, suivante, ctx.labels)}
                      </span>
                    </div>
                    {(s.derivations.length > 0 || s.autres) && (
                      <div className="mt-1 space-y-1.5 border-l-2 border-dashed border-signal-loss/70 pl-2 text-[11px] leading-snug">
                        <div className="font-bold text-signal-loss">↓ {t("Non")}</div>
                        {s.derivations.map((d) => (
                          <Derivation key={d.vers} ctx={ctx} vers={d.vers} p={d.p} kind={d.kind} />
                        ))}
                        {s.autres && (
                          <div className="text-text-subtle">
                            {t("+{n} cas plus rares ({p})", { n: s.autres.n, p: formatPercent(s.autres.p) })}
                          </div>
                        )}
                      </div>
                    )}
                  </div>
                  <span className="mt-[58px] flex flex-none flex-col items-center px-1 text-[11px] font-bold text-signal-gain">
                    <span className="whitespace-nowrap">
                      {t("Oui")} {s.pSuivante != null ? formatPercent(s.pSuivante) : ""}
                    </span>
                    <span className="h-[3px] w-12 bg-signal-gain" />
                  </span>
                </>
              )}
            </div>
          );
        })}
      </div>
    </ZoneZoom>
  );
}

// ---------------------------------------------------------------------------------------------
// Vue « Tableau »

function VueTableau({ ctx }: { ctx: Contexte }) {
  const [chemin, setChemin] = useState(true);
  const lignes = useMemo(() => tableau(ctx.plan, chemin), [ctx.plan, chemin]);
  const toutes = useMemo(() => tableau(ctx.plan, false).length, [ctx.plan]);
  const nChemin = useMemo(() => tableau(ctx.plan, true).length, [ctx.plan]);
  return (
    <div className="space-y-2">
      <div className="flex gap-2 text-xs">
        {(
          [
            [true, t("Chemin recommandé ({n})", { n: nChemin })],
            [false, t("Toutes les situations ({n})", { n: toutes })],
          ] as [boolean, string][]
        ).map(([v, nom]) => (
          <button
            key={String(v)}
            type="button"
            aria-pressed={chemin === v}
            onClick={() => setChemin(v)}
            className={`rounded-chip border px-2 py-0.5 ${chemin === v ? "border-accent bg-accent text-accent-ink" : "border-ink-600 text-text-primary hover:bg-ink-800"}`}
          >
            {nom}
          </button>
        ))}
      </div>
      <div className="overflow-hidden rounded-panel border border-ink-700 bg-ink-950">
        <table className="w-full text-xs">
          <thead className="text-left text-text-subtle">
            <tr className="border-b border-ink-700">
              <th className="px-3 py-2 font-normal">{t("Si l'objet est…")}</th>
              <th className="px-3 py-2 font-normal">{t("Utilise")}</th>
              <th className="px-3 py-2 font-normal">{t("Chance d'avancer")}</th>
              <th className="px-3 py-2 text-right font-normal" title={t("Coût espéré pour finir depuis cet état")}>
                {t("Reste")}
              </th>
            </tr>
          </thead>
          <tbody>
            {lignes.map((l, i) => {
              const n = ctx.plan.nodes[l.id];
              if (!n || n.kind !== "action") return null;
              const premier = l.id === ctx.plan.rootId;
              const abandon = n.action.isAbandon;
              return (
                <tr
                  key={l.id}
                  className={`border-t border-ink-800 align-middle ${premier ? "bg-accent/10 shadow-[inset_3px_0_0_var(--color-accent)]" : ""}`}
                  title={ctx.etat(n)}
                >
                  <td className="px-3 py-2">
                    <span className="flex flex-wrap items-center gap-1.5">
                      {chemin && <span className="font-mono text-text-subtle">{i + 1}.</span>}
                      {premier && (
                        <b className="text-[11px] text-accent">{ctx.depuisObjet ? t("TON OBJET") : t("DÉPART")} ▸</b>
                      )}
                      <Etiquettes ctx={ctx} n={n} />
                    </span>
                  </td>
                  <td className="px-3 py-2">
                    <span className="flex items-center gap-2 font-semibold">
                      <Pastille label={n.action.label} abandon={abandon} taille={26} />
                      <span className={abandon ? "text-signal-loss" : "text-[13px] font-bold text-accent"}>
                        {abandon ? t("Abandonner l'objet, repartir d'une base") : t(n.action.label)}
                      </span>
                      {n.repeat && n.repeat.expectedAttempts > 1.05 && (
                        <span className="font-mono font-normal text-text-subtle">~{formatCount(n.repeat.expectedAttempts)}×</span>
                      )}
                      {repartDUneBase(n) && <AcheterBase ctx={ctx} />}
                    </span>
                  </td>
                  <td className="px-3 py-2">
                    {l.avance == null ? (
                      <span className="text-text-subtle">—</span>
                    ) : (
                      <span className="flex items-center gap-2">
                        <span className="h-1.5 rounded bg-signal-gain" style={{ width: Math.max(2, l.avance * 140) }} />
                        <b className="text-signal-gain">{formatPercent(l.avance)}</b>
                      </span>
                    )}
                  </td>
                  <td className="px-3 py-2 text-right font-mono font-semibold text-text-primary">{ctx.cout(n.costToGo)}</td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
      <p className="text-[11px] text-text-subtle">
        {t("Trouve la ligne qui ressemble à ton objet : elle dit quelle monnaie utiliser. « Chance d'avancer » : la chance que l'objet se rapproche de l'objectif à cet essai.")}
      </p>
    </div>
  );
}

// ---------------------------------------------------------------------------------------------
// Vue « Arbre »

function VueGraphe({ ctx, seuil, bouton }: { ctx: Contexte; seuil: number; bouton: string }) {
  const { plan } = ctx;
  const g: Graphe = useMemo(() => graphe(plan, seuil), [plan, seuil]);
  const [retours, setRetours] = useState(false);
  const [zoom, setZoom] = useState(1);
  const [pleinEcran, setPleinEcran] = useState(false);
  const [choisie, setChoisie] = useState<string | null>(null);
  const [defil, setDefil] = useState({ l: 0, t: 0, w: 1, h: 1 });
  const zone = useRef<HTMLDivElement>(null);
  const zoomCourant = useRef(zoom);
  zoomCourant.current = zoom;
  const glisse = useRef<{ x: number; y: number; sx: number; sy: number; bouge: boolean } | null>(null);
  const pos = new Map(g.cases.map((c) => [c.id, c]));
  const x = (id: string) => MARGE + pos.get(id)!.col * PAS_X;
  const y = (id: string) => MARGE + pos.get(id)!.row * PAS_Y;
  const largeur = MARGE * 2 + (g.colonnes - 1) * PAS_X + L;
  const hauteur = MARGE * 2 + (g.lignes - 1) * PAS_Y + H + (retours ? 44 : 0);
  const surligne = choisie ? cheminVers(g, choisie) : null;

  const relireDefil = () => {
    const el = zone.current;
    if (el) setDefil({ l: el.scrollLeft, t: el.scrollTop, w: el.clientWidth, h: el.clientHeight });
  };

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

  /** Zoom qui fait tenir tout l'arbre dans la zone (sans descendre sous `plancher`). */
  const ajuster = (plancher = ZOOM_MIN) => {
    const el = zone.current;
    if (!el) return;
    setZoom(borner(Math.max(plancher, Math.min((el.clientWidth - 2) / largeur, (el.clientHeight - 2) / hauteur, 1))));
    el.scrollTo({ left: 0, top: 0 });
    requestAnimationFrame(relireDefil);
  };

  // Nouveau plan, nouveau filtre ou plein écran : l'arbre se recale pour tenir dans la zone.
  useEffect(() => {
    setChoisie(null);
    requestAnimationFrame(() => ajuster(0.6));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [plan, seuil, pleinEcran]);

  /** Recentre sur la première case (l'objet copié, ou la base neuve). */
  const recentrer = () => {
    setChoisie(null);
    zone.current?.scrollTo({ left: 0, top: 0, behavior: "smooth" });
  };

  const debordant = largeur * zoom > defil.w + 4 || hauteur * zoom > defil.h + 4;

  return (
    <div className={pleinEcran ? "fixed inset-0 z-50 flex flex-col gap-2 bg-ink-950 p-4" : "space-y-2"}>
      <div className="flex flex-wrap items-center gap-3 text-xs text-text-subtle">
        <label className="flex items-center gap-1.5">
          <input
            type="checkbox"
            checked={retours}
            onChange={(e) => setRetours(e.target.checked)}
            className="accent-[var(--color-accent)]"
          />
          {t("retours en arrière")}
        </label>
        <span>{t("Clique une case pour voir son chemin.")}</span>
        <span className="ml-auto flex items-center gap-1">
          {(
            [
              ["−", () => setZoom((z) => borner(z - 0.1)), nt("Dézoomer")],
              [`${Math.round(zoom * 100)} %`, () => setZoom(1), nt("Taille réelle")],
              ["+", () => setZoom((z) => borner(z + 0.1)), nt("Zoomer")],
            ] as [string, () => void, string][]
          ).map(([txt, f, aide], i) => (
            <button key={i} type="button" onClick={f} aria-label={t(aide)} title={t(aide)} className={bouton}>
              {txt}
            </button>
          ))}
          <button type="button" onClick={recentrer} title={t("Revenir à la première case")} className={bouton}>
            {t("Recentrer")}
          </button>
          <button type="button" onClick={() => ajuster()} title={t("Faire tenir tout l'arbre dans la zone")} className={bouton}>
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

      <div className={`relative ${pleinEcran ? "min-h-0 flex-1" : ""}`}>
        <div
          ref={zone}
          className={`overflow-auto rounded-panel border border-ink-700 bg-ink-950 cursor-grab active:cursor-grabbing select-none ${
            pleinEcran ? "h-full" : "max-h-[560px]"
          }`}
          onScroll={relireDefil}
          onPointerDown={(e) => {
            if (e.button !== 0) return;
            const el = e.currentTarget;
            glisse.current = { x: e.clientX, y: e.clientY, sx: el.scrollLeft, sy: el.scrollTop, bouge: false };
          }}
          onPointerMove={(e) => {
            const gl = glisse.current;
            if (!gl) return;
            if (!gl.bouge && Math.hypot(e.clientX - gl.x, e.clientY - gl.y) < 4) return;
            if (!gl.bouge) e.currentTarget.setPointerCapture(e.pointerId);
            gl.bouge = true;
            e.currentTarget.scrollLeft = gl.sx - (e.clientX - gl.x);
            e.currentTarget.scrollTop = gl.sy - (e.clientY - gl.y);
          }}
          onPointerUp={() => {
            // Un clic sans glisser hors d'une case retire la mise en évidence.
            setTimeout(() => (glisse.current = null));
          }}
          onPointerCancel={() => (glisse.current = null)}
          onClick={(e) => {
            if (glisse.current?.bouge) return;
            const c = (e.target as HTMLElement).closest<HTMLElement>("[data-case]");
            const id = c?.dataset.case ?? null;
            setChoisie((v) => (id && v !== id ? id : null));
          }}
        >
          <div style={{ width: largeur * zoom, height: hauteur * zoom }}>
            <div className="relative origin-top-left" style={{ width: largeur, height: hauteur, transform: `scale(${zoom})` }}>
              <svg width={largeur} height={hauteur} className="absolute inset-0" aria-hidden>
                <defs>
                  {(["gain", "loss"] as const).map((c) => (
                    <marker key={c} id={`fleche-${c}`} viewBox="0 0 8 8" refX="6" refY="4" markerWidth="4" markerHeight="4" orient="auto">
                      <path d="M0,0 L8,4 L0,8 z" fill={`var(--color-signal-${c})`} />
                    </marker>
                  ))}
                </defs>
                {g.liens
                  .filter((l) => retours || !l.retour)
                  .sort((a, b) => Number(a.principal) - Number(b.principal))
                  .map((l) => {
                    const c = l.kind === "success" ? "gain" : "loss";
                    let d: string;
                    let lx: number;
                    let ly: number;
                    if (l.retour) {
                      // Arc sous l'arbre, de la sortie du nœud vers l'entrée de l'état déjà placé.
                      const x1 = x(l.de) + L / 2;
                      const x2 = x(l.vers) + L / 2;
                      const bas = MARGE + (g.lignes - 1) * PAS_Y + H + 34;
                      d = `M${x1},${y(l.de) + H} C${x1},${bas} ${x2},${bas} ${x2},${y(l.vers) + H}`;
                      lx = (x1 + x2) / 2;
                      ly = bas - 8;
                    } else {
                      const x1 = x(l.de) + L;
                      const y1 = y(l.de) + H / 2;
                      const x2 = x(l.vers);
                      const y2 = y(l.vers) + H / 2;
                      const m = (x1 + x2) / 2;
                      d = `M${x1},${y1} C${m},${y1} ${m},${y2} ${x2 - 4},${y2}`;
                      lx = l.principal ? m : x2 - 26;
                      ly = l.principal ? y1 - 8 : y2 - 7;
                    }
                    const cle = `${l.de}>${l.vers}`;
                    const enEvidence = surligne ? surligne.liens.has(cle) : l.principal;
                    const estompe = surligne ? !enEvidence : false;
                    const epaisseur = 1.2 + l.p * 6;
                    return (
                      <g key={cle} opacity={estompe ? 0.15 : enEvidence ? 1 : 0.6}>
                        <path
                          d={d}
                          fill="none"
                          stroke={`var(--color-signal-${c})`}
                          strokeWidth={enEvidence ? epaisseur + 1.5 : epaisseur}
                          strokeDasharray={c === "loss" ? "6 4" : undefined}
                          markerEnd={`url(#fleche-${c})`}
                          style={enEvidence ? { filter: `drop-shadow(0 0 4px var(--color-signal-${c}))` } : undefined}
                        />
                        <text
                          x={lx}
                          y={ly}
                          textAnchor="middle"
                          fontSize={enEvidence ? 14 : 11}
                          fontWeight={enEvidence ? 700 : 500}
                          fill={enEvidence ? `var(--color-signal-${c})` : "var(--color-text-muted)"}
                          stroke="var(--color-ink-950)"
                          strokeWidth={4}
                          paintOrder="stroke"
                        >
                          {formatPercent(l.p)}
                        </text>
                      </g>
                    );
                  })}
              </svg>

              {g.cases.map((c) => {
                const premier = c.id === g.principal[0];
                const sur = surligne ? surligne.cases.has(c.id) : g.principal.includes(c.id);
                const autres = g.autres[c.id];
                const n = noeudDe(plan, c.id);
                return (
                  <div
                    key={c.id}
                    data-case={c.id}
                    className={`absolute flex cursor-pointer flex-col gap-1 rounded-chip border px-2.5 py-2 text-[11.5px] leading-tight transition-opacity ${
                      c.id === BUT
                        ? "border-signal-gain bg-signal-gain/10"
                        : premier
                            ? "border-accent bg-ink-850 shadow-[0_0_0_2px_rgba(224,176,97,0.25)]"
                            : sur
                              ? "border-signal-gain/80 bg-ink-900"
                              : "border-ink-600 bg-ink-900"
                    } ${surligne && !sur ? "opacity-35" : ""} ${choisie === c.id ? "ring-2 ring-accent" : ""}`}
                    style={{ left: x(c.id), top: y(c.id), width: L, height: H }}
                    title={n && c.id !== BUT ? ctx.etat(n) : undefined}
                  >
                    {premier && (
                      <span className="absolute -top-[17px] left-1 text-[11px] font-bold text-accent">
                        ▼ {ctx.depuisObjet ? t("Tu es ici") : t("Départ")}
                      </span>
                    )}
                    <ContenuCase
                      ctx={ctx}
                      id={c.id}
                      coin={
                        g.abandon[c.id] != null && (
                          <span className="font-mono text-signal-loss" title={t("Chance d'abandonner l'objet à cette étape")}>
                            ✕ {formatPercent(g.abandon[c.id]!)}
                          </span>
                        )
                      }
                      pied={
                        autres && (
                          <span title={t("{n} résultat(s) plus rare(s) non dessiné(s)", { n: autres.n })}>
                            +{autres.n} ({formatPercent(autres.p)})
                          </span>
                        )
                      }
                    />
                  </div>
                );
              })}
            </div>
          </div>
        </div>
        {debordant && (
          <MiniCarte
            g={g}
            largeur={largeur}
            hauteur={hauteur}
            zoom={zoom}
            defil={defil}
            aller={(l, h) => zone.current?.scrollTo({ left: l, top: h })}
          />
        )}
      </div>
      <p className="text-[11px] text-text-subtle">
        {t("Chaque case est un état de l'objet et la monnaie à utiliser ; « reste » est le coût espéré pour finir depuis cet état, ✕ la chance d'abandonner l'objet. Flèches épaisses : chances élevées ; en vert vif, le chemin recommandé.")}{" "}
        {t("Glisse pour te déplacer, Ctrl + molette pour zoomer.")}
      </p>
    </div>
  );
}

/** Mini-carte en bas à droite : toutes les cases et la partie visible ; un clic y déplace la vue. */
function MiniCarte({
  g,
  largeur,
  hauteur,
  zoom,
  defil,
  aller,
}: {
  g: Graphe;
  largeur: number;
  hauteur: number;
  zoom: number;
  defil: { l: number; t: number; w: number; h: number };
  aller: (left: number, top: number) => void;
}) {
  const W = 168;
  const k = W / largeur;
  const Hm = Math.max(30, hauteur * k);
  return (
    <svg
      width={W}
      height={Hm}
      className="absolute bottom-3 right-3 cursor-pointer rounded border border-ink-600 bg-ink-900/90"
      aria-label={t("Mini-carte de l'arbre")}
      onClick={(e) => {
        const r = e.currentTarget.getBoundingClientRect();
        const cx = (e.clientX - r.left) / k;
        const cy = (e.clientY - r.top) / k;
        aller(cx * zoom - defil.w / 2, cy * zoom - defil.h / 2);
      }}
    >
      {g.cases.map((c) => (
        <rect
          key={c.id}
          x={(MARGE + c.col * PAS_X) * k}
          y={(MARGE + c.row * PAS_Y) * k}
          width={L * k}
          height={H * k}
          rx={1.5}
          fill={g.principal.includes(c.id) ? "var(--color-signal-gain)" : "var(--color-ink-600)"}
          opacity={0.8}
        />
      ))}
      <rect
        x={(defil.l / zoom) * k}
        y={(defil.t / zoom) * k}
        width={(defil.w / zoom) * k}
        height={(defil.h / zoom) * k}
        fill="none"
        stroke="var(--color-accent)"
        strokeWidth={1.5}
      />
    </svg>
  );
}
