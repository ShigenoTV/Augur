import "@augur/ui/styles.css";
import { cx, Icon, Kbd, locale, t, useLangue } from "@augur/ui";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { StrictMode, useEffect, useLayoutEffect, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { commands, isAppError, isTauri, on, suivreLangue, OVERLAY_SCALE_MAX, OVERLAY_SCALE_MIN, type CalculatorRates } from "../bridge";
import { afficherRaccourci, SHORTCUTS_PAR_DEFAUT } from "../index/shortcuts";
import { afficher, calculer, enSaisie, inserer, taper } from "./calcul";
import { APERCU, favoris, unites, valeurEn } from "./cours";

/** Calculs gardés sous l'affichage (clic : le résultat repart dans le calcul). */
const HISTORIQUE_MAX = 3;
/** Unité choisie, retenue d'une ouverture à l'autre. */
const CLE_UNITE = "augur.calculatrice.unite";

const TOUCHES: { label: string; touche: string; genre?: "op" | "egal" | "effacer" | "retour" }[] = [
  { label: "C", touche: "C", genre: "effacer" },
  { label: "(", touche: "(" },
  { label: ")", touche: ")" },
  { label: "÷", touche: "/", genre: "op" },
  { label: "7", touche: "7" },
  { label: "8", touche: "8" },
  { label: "9", touche: "9" },
  { label: "×", touche: "*", genre: "op" },
  { label: "4", touche: "4" },
  { label: "5", touche: "5" },
  { label: "6", touche: "6" },
  { label: "−", touche: "-", genre: "op" },
  { label: "1", touche: "1" },
  { label: "2", touche: "2" },
  { label: "3", touche: "3" },
  { label: "+", touche: "+", genre: "op" },
  { label: "0", touche: "0" },
  { label: ",", touche: "," },
  { label: "⌫", touche: "Backspace", genre: "retour" },
  { label: "=", touche: "=", genre: "egal" },
];

type Ligne = { calcul: string; resultat: number };

function Calculatrice() {
  useLangue();
  const loc = locale();
  const [calcul, setCalcul] = useState("");
  const [historique, setHistorique] = useState<Ligne[]>([]);
  const [erreur, setErreur] = useState<string | null>(null);
  const [clavier, setClavier] = useState(false);
  const [raccourci, setRaccourci] = useState(SHORTCUTS_PAR_DEFAUT.calculator);
  const [cours, setCours] = useState<CalculatorRates | null>(isTauri() ? null : APERCU);
  const [coursErreur, setCoursErreur] = useState<string | null>(null);
  const [toutes, setToutes] = useState(false);
  const [unite, setUnite] = useState<string>(() => localStorage.getItem(CLE_UNITE) ?? "");
  const panneau = useRef<HTMLDivElement>(null);
  const etat = useRef({ calcul, historique });
  etat.current = { calcul, historique };

  // Heure du dernier relevé des cours, et relevé en cours (bouton « actualiser »).
  const [releve, setReleve] = useState<Date | null>(isTauri() ? null : new Date());
  const [enCours, setEnCours] = useState(false);
  const charger = (actualiser = false) => {
    if (!isTauri()) return setReleve(new Date());
    setCoursErreur(null);
    setEnCours(true);
    void commands
      .getCalculatorRates(actualiser)
      .then((c) => {
        setCours(c);
        setReleve(new Date());
      })
      .catch((e: unknown) => setCoursErreur(isAppError(e) ? e.message : String(e)))
      .finally(() => setEnCours(false));
  };

  // À chaque ouverture : cours et raccourci relus, saisie au clavier coupée.
  useEffect(() => {
    if (!isTauri()) return;
    const relire = () => {
      charger();
      void commands
        .getSettings()
        .then((s) => {
          setRaccourci(s.shortcuts?.calculator ?? SHORTCUTS_PAR_DEFAUT.calculator);
          const pct = Math.min(OVERLAY_SCALE_MAX, Math.max(OVERLAY_SCALE_MIN, s.overlay?.scale || 100));
          document.documentElement.style.setProperty("--augur-scale", String((pct / 100) * 1.1));
        })
        .catch(() => undefined);
    };
    relire();
    const ecoutes = [
      on.calculatorVisible((visible) => visible && relire()),
      on.calculatorKeyboard(setClavier),
      on.overlaySettings((o) => {
        const pct = Math.min(OVERLAY_SCALE_MAX, Math.max(OVERLAY_SCALE_MIN, o.scale || 100));
        document.documentElement.style.setProperty("--augur-scale", String((pct / 100) * 1.1));
      }),
    ];
    // Clic dans le jeu : la fenêtre perd le focus, la saisie au clavier s'arrête.
    const perdu = () => void commands.setCalculatorKeyboard(false).catch(() => undefined);
    window.addEventListener("blur", perdu);
    return () => {
      ecoutes.forEach((p) => void p.then((f) => f()));
      window.removeEventListener("blur", perdu);
    };
  }, []);

  // La fenêtre épouse la calculatrice : aucune zone transparente ne vole les clics au jeu.
  useLayoutEffect(() => {
    if (!isTauri() || !panneau.current) return;
    const el = panneau.current;
    document.documentElement.style.overflow = "hidden";
    const observer = new ResizeObserver(() => {
      const r = el.getBoundingClientRect();
      if (r.width > 0 && r.height > 0) void commands.fitCalculator(r.width, r.height).catch(() => undefined);
    });
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  const egal = () => {
    const { calcul: c, historique: h } = etat.current;
    const r = calculer(c);
    if (!r) return;
    if (!r.ok) return setErreur(r.erreur);
    setErreur(null);
    setHistorique([{ calcul: c, resultat: r.valeur }, ...h].slice(0, HISTORIQUE_MAX));
    setCalcul(enSaisie(r.valeur, loc));
  };

  const appuyer = (touche: string) => {
    setErreur(null);
    if (touche === "=" || touche === "Enter") return egal();
    if (touche === "C") return setCalcul("");
    if (touche === "Backspace") return setCalcul((c) => c.slice(0, -1));
    setCalcul((c) => taper(c, touche));
  };

  // Saisie au clavier (fenêtre au premier plan seulement).
  useEffect(() => {
    const touche = (e: KeyboardEvent) => {
      if (e.ctrlKey || e.altKey || e.metaKey) return;
      if (e.key === "Escape") {
        e.preventDefault();
        return void (isTauri() ? commands.setCalculatorKeyboard(false).catch(() => undefined) : setClavier(false));
      }
      const k = e.key === "Delete" ? "C" : e.key === "x" || e.key === "X" ? "*" : e.key;
      if (/^[0-9+\-*/().,=]$/.test(k) || ["Enter", "Backspace", "C"].includes(k) || k === "c") {
        e.preventDefault();
        appuyer(k === "c" ? "C" : k);
      }
    };
    window.addEventListener("keydown", touche);
    return () => window.removeEventListener("keydown", touche);
  }, [loc]);

  const unitesJeu = unites(cours?.game ?? "poe2");
  const uniteActive = unitesJeu.find((u) => u.id === unite) ?? unitesJeu[0]!;
  const changerUnite = (id: string) => {
    setUnite(id);
    localStorage.setItem(CLE_UNITE, id);
  };
  const insererCours = (id: string) => {
    if (!cours) return;
    const v = valeurEn(cours, id, uniteActive.id);
    if (v === null) return;
    setErreur(null);
    setCalcul((c) => inserer(c, enSaisie(v, loc)));
  };

  const apercu = calculer(calcul);
  const liste = cours ? (toutes ? cours.rates : favoris(cours)) : [];

  const prendreClavier = () => {
    if (!isTauri()) return setClavier(true);
    void commands.setCalculatorKeyboard(true).catch(() => undefined);
  };

  return (
    <div ref={panneau} className="inline-block" style={{ zoom: "var(--augur-scale)" }}>
      <div className="augur-panel w-[236px] p-2.5 text-xs">
        <header
          className="-mx-2.5 -mt-2.5 mb-2 flex cursor-move items-center gap-1.5 rounded-t-panel border-b border-ink-700 px-2.5 py-1.5"
          title={t("Glisser pour déplacer la calculatrice (elle reste à cette place)")}
          onMouseDown={(e) => {
            if (e.button !== 0 || !isTauri() || (e.target as HTMLElement).closest("button")) return;
            void getCurrentWindow().startDragging().catch(() => undefined);
          }}
        >
          <span className="flex-1 font-semibold text-text-primary">{t("Calculatrice")}</span>
          {raccourci && <Kbd>{afficherRaccourci(raccourci)}</Kbd>}
          <button
            type="button"
            onClick={() => (isTauri() ? void commands.hideCalculator() : undefined)}
            className="rounded-chip px-1 text-text-subtle hover:text-text-primary"
            title={t("Fermer la calculatrice")}
            aria-label={t("Fermer la calculatrice")}
          >
            ✕
          </button>
        </header>

        {historique.length > 0 && (
          <ul className="mb-1 space-y-0.5 text-right text-2xs text-text-subtle">
            {[...historique].reverse().map((l, i) => (
              <li key={`${i}-${l.calcul}`}>
                <button
                  type="button"
                  className="hover:text-text-muted"
                  title={t("Reprendre ce résultat")}
                  onClick={() => setCalcul((c) => inserer(c, enSaisie(l.resultat, loc)))}
                >
                  {l.calcul} = <span className="text-text-muted">{afficher(l.resultat, loc)}</span>
                </button>
              </li>
            ))}
          </ul>
        )}

        <button
          type="button"
          onClick={prendreClavier}
          className={cx(
            "block w-full rounded-chip border bg-ink-950 px-2 py-1.5 text-right",
            clavier ? "border-accent" : "border-ink-700 hover:border-ink-600",
          )}
          title={clavier ? t("Clavier actif : Entrée pour le résultat, Échap pour rendre la main au jeu") : t("Clique ici pour taper au clavier")}
        >
          <span className="block min-h-5 break-all font-mono text-base text-text-primary">
            {calcul || <span className="text-text-subtle">0</span>}
            {clavier && <span className="animate-pulse text-accent">|</span>}
          </span>
          <span className={cx("block min-h-4 font-mono text-2xs", erreur ? "text-signal-loss" : "text-text-subtle")}>
            {erreur
              ? t(erreur)
              : apercu?.ok && calcul !== enSaisie(apercu.valeur, loc)
                ? `= ${afficher(apercu.valeur, loc)}`
                : ""}
          </span>
        </button>
        <p className="mt-0.5 text-2xs text-text-subtle">
          {clavier ? t("Clavier actif · Échap : retour au jeu") : t("Clique l'affichage pour le clavier")}
        </p>

        <div className="mt-1.5 grid grid-cols-4 gap-1">
          {TOUCHES.map((k) => (
            <button
              key={k.label}
              type="button"
              onClick={() => appuyer(k.touche)}
              className={cx(
                "h-8 rounded-chip border font-mono text-sm",
                k.genre === "egal"
                  ? "border-accent bg-accent text-accent-ink hover:bg-accent-strong"
                  : k.genre === "op"
                    ? "border-ink-600 bg-ink-800 text-accent hover:bg-ink-700"
                    : k.genre === "effacer" || k.genre === "retour"
                      ? "border-ink-600 bg-ink-850 text-text-muted hover:bg-ink-700"
                      : "border-ink-700 bg-ink-900 text-text-primary hover:bg-ink-800",
              )}
            >
              {k.label}
            </button>
          ))}
        </div>

        <div className="augur-divider my-2" />
        <div className="mb-1 flex items-center gap-1">
          <span className="flex-1 text-2xs text-text-subtle">{t("Cours du marché en")}</span>
          <div role="radiogroup" aria-label={t("Unité")} className="flex gap-0.5">
            {unitesJeu.map((u) => (
              <button
                key={u.id}
                type="button"
                role="radio"
                aria-checked={u.id === uniteActive.id}
                onClick={() => changerUnite(u.id)}
                className={cx(
                  "rounded-chip border px-1.5 text-2xs",
                  u.id === uniteActive.id ? "border-accent text-accent" : "border-ink-600 text-text-subtle hover:text-text-muted",
                )}
              >
                {u.court}
              </button>
            ))}
          </div>
        </div>
        {coursErreur ? (
          <p className="text-2xs text-signal-warn">
            {t(coursErreur)}{" "}
            <button type="button" onClick={() => charger(true)} className="underline hover:text-text-primary">
              {t("réessayer")}
            </button>
          </p>
        ) : !cours ? (
          <p className="text-2xs text-text-subtle">{t("Chargement des cours…")}</p>
        ) : (
          <>
            <div className={cx("grid grid-cols-2 gap-1", toutes && "max-h-40 overflow-y-auto pr-0.5")}>
              {liste.map((r) => {
                const v = valeurEn(cours, r.id, uniteActive.id);
                return (
                  <button
                    key={r.id}
                    type="button"
                    disabled={v === null}
                    onClick={() => insererCours(r.id)}
                    title={t("Ajoute au calcul le cours de 1 {nom} en {unite}", { nom: r.name, unite: uniteActive.nom })}
                    className="flex items-baseline justify-between gap-1 rounded-chip border border-ink-700 bg-ink-900 px-1.5 py-0.5 text-left text-2xs hover:border-accent"
                  >
                    <span className="truncate text-text-muted">{r.name.replace(/ Orb$|^Orb of /, "")}</span>
                    <span className="shrink-0 font-mono text-text-primary">{v === null ? "—" : afficher(v, loc)}</span>
                  </button>
                );
              })}
            </div>
            <div className="mt-1 flex items-center gap-2 text-2xs text-text-subtle">
              <span className="min-w-0 flex-1 truncate">{cours.league}</span>
              <button
                type="button"
                disabled={enCours}
                onClick={() => charger(true)}
                className="flex items-center gap-1 hover:text-text-muted disabled:opacity-60"
                title={t("Actualiser les cours des devises")}
              >
                <span className={cx("inline-block", enCours && "animate-spin")} aria-hidden>
                  ↻
                </span>
                {enCours
                  ? t("actualisation…")
                  : releve
                    ? releve.toLocaleTimeString(loc, { hour: "2-digit", minute: "2-digit" })
                    : t("actualiser")}
              </button>
              <button type="button" onClick={() => setToutes((v) => !v)} className="flex shrink-0 items-center gap-1 hover:text-text-muted">
                <Icon name={toutes ? "up" : "down"} size={9} />
                {toutes ? t("moins") : t("toutes")}
              </button>
            </div>
          </>
        )}
      </div>
    </div>
  );
}

suivreLangue();

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <Calculatrice />
  </StrictMode>,
);
