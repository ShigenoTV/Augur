/**
 * Retours visuels de la fenêtre principale (idées n°5, 10, 12 et 13 du 29/12/2026) :
 * squelettes de chargement, chiffres qui s'animent quand ils changent, erreur de
 * chargement avec « Réessayer », petites notifications avec « Annuler ».
 */
import { Icon, t } from "@augur/ui";
import { createContext, useCallback, useContext, useEffect, useRef, useState, type ReactNode } from "react";

/** Lignes grisées qui ondulent pendant un chargement. */
export function Skeleton({ lignes = 3, className = "" }: { lignes?: number; className?: string }) {
  return (
    <div className={`space-y-2 ${className}`} role="status" aria-label={t("Chargement…")}>
      {Array.from({ length: lignes }, (_, i) => (
        <span
          key={i}
          className="block h-3 rounded-chip bg-[linear-gradient(90deg,var(--color-ink-800),var(--color-ink-700),var(--color-ink-800))] bg-[length:200px_100%] motion-safe:animate-[augur-shimmer_1.2s_linear_infinite]"
          style={{ width: `${[92, 76, 84, 64][i % 4]}%` }}
        />
      ))}
    </div>
  );
}

/** Erreur de chargement d'une carte : la raison, et un bouton pour réessayer. */
export function ErreurChargement({ message, onRetry }: { message: string; onRetry?: () => void }) {
  return (
    <div className="flex flex-wrap items-center gap-2 rounded-chip border border-signal-warn/40 bg-ink-950 px-3 py-2 text-xs" role="alert">
      <span className="text-signal-warn">
        <Icon name="alert" size={14} />
      </span>
      <span className="text-text-muted">{message}</span>
      {onRetry && (
        <button
          type="button"
          onClick={onRetry}
          className="ml-auto rounded-chip border border-ink-600 px-2 py-0.5 text-text-primary hover:bg-ink-800"
        >
          {t("Réessayer")}
        </button>
      )}
    </div>
  );
}

/** Durée de l'animation d'un chiffre (ms). */
const DUREE_CHIFFRE = 450;

/** Un nombre lu dans un texte, avec ce qui l'entoure et sa mise en forme. */
type NombreLu = { avant: string; nombre: number; decimales: number; sep: string; milliers: string; apres: string };

/** Premier nombre d'un texte (« 12,5 ex », « +3.2 % », « 12 345 »), avec son préfixe et son suffixe. */
export function decouperNombre(texte: string): NombreLu | null {
  // Milliers : espace (français) ou virgule (anglais) suivie de trois chiffres.
  const m = /^(.*?)(-?\d{1,3}([ \u202f\u00a0,])\d{3}(?:\3\d{3})*(?:\.\d+)?|-?\d+(?:[.,]\d+)?)(.*)$/s.exec(texte);
  if (!m) return null;
  const [, avant = "", brut = "", groupe, apres = ""] = m;
  const milliers = groupe ?? "";
  const sansMilliers = milliers ? brut.split(milliers).join("") : brut;
  const sep = sansMilliers.includes(",") ? "," : ".";
  const decimales = sansMilliers.split(/[.,]/)[1]?.length ?? 0;
  return { avant, nombre: Number(sansMilliers.replace(",", ".")), decimales, sep, milliers, apres };
}

/** Le nombre `n` écrit comme `modele` (décimales, séparateurs), dans son texte. */
export function ecrireNombre(n: number, modele: NombreLu): string {
  const [entier = "0", dec] = Math.abs(n).toFixed(modele.decimales).split(".");
  const groupe = modele.milliers ? entier.replace(/\B(?=(\d{3})+(?!\d))/g, modele.milliers) : entier;
  const signe = n < 0 && Number(n.toFixed(modele.decimales)) !== 0 ? "-" : "";
  return `${modele.avant}${signe}${groupe}${dec ? modele.sep + dec : ""}${modele.apres}`;
}

const reduit = () => typeof window !== "undefined" && window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;

/**
 * Texte chiffré qui défile de l'ancienne à la nouvelle valeur, avec un éclair vert (hausse) ou
 * rouge (baisse). `sens` : quel sens est bon (« baisse » pour un coût, « neutre » : éclair doré). Sans
 * nombre, le texte reste tel quel.
 */
export function Chiffre({ value, sens = "hausse" }: { value: string; sens?: "hausse" | "baisse" | "neutre" }) {
  const [affiche, setAffiche] = useState(value);
  const [eclair, setEclair] = useState<"bon" | "mauvais" | "neutre" | null>(null);
  const precedent = useRef(value);

  useEffect(() => {
    const avant = decouperNombre(precedent.current);
    const apres = decouperNombre(value);
    precedent.current = value;
    if (!avant || !apres || avant.nombre === apres.nombre || reduit()) {
      setAffiche(value);
      return;
    }
    const monte = apres.nombre > avant.nombre;
    setEclair(sens === "neutre" ? "neutre" : monte === (sens === "hausse") ? "bon" : "mauvais");
    const debut = performance.now();
    let frame = 0;
    const pas = (now: number) => {
      const k = Math.min(1, (now - debut) / DUREE_CHIFFRE);
      const lisse = 1 - (1 - k) ** 3;
      if (k >= 1) {
        setAffiche(value);
        return;
      }
      setAffiche(ecrireNombre(avant.nombre + (apres.nombre - avant.nombre) * lisse, apres));
      frame = requestAnimationFrame(pas);
    };
    frame = requestAnimationFrame(pas);
    const fin = setTimeout(() => setEclair(null), 900);
    return () => {
      cancelAnimationFrame(frame);
      clearTimeout(fin);
    };
  }, [value, sens]);

  return (
    <span
      className={`rounded-sm transition-colors duration-700 ${
        eclair === "bon" ? "bg-signal-gain/20" : eclair === "mauvais" ? "bg-signal-loss/20" : eclair === "neutre" ? "bg-accent/15" : "bg-transparent"
      }`}
    >
      {affiche}
    </span>
  );
}

type Notification = { id: number; texte: string; annuler?: () => void };

const NotificationsContext = createContext<(texte: string, annuler?: () => void) => void>(() => undefined);

/** Durée d'affichage d'une notification (ms). */
export const DUREE_NOTIFICATION = 5_000;

/** Petites notifications en bas à droite de la fenêtre, avec « Annuler » quand l'action s'annule. */
export function NotificationsProvider({ children }: { children: ReactNode }) {
  const [liste, setListe] = useState<Notification[]>([]);
  const suivant = useRef(0);

  const retirer = useCallback((id: number) => setListe((l) => l.filter((n) => n.id !== id)), []);
  const notifier = useCallback(
    (texte: string, annuler?: () => void) => {
      const id = ++suivant.current;
      setListe((l) => [...l.slice(-2), { id, texte, annuler }]);
      setTimeout(() => retirer(id), DUREE_NOTIFICATION);
    },
    [retirer],
  );

  return (
    <NotificationsContext.Provider value={notifier}>
      {children}
      <div className="pointer-events-none fixed bottom-4 right-4 z-50 flex flex-col items-end gap-2" aria-live="polite">
        {liste.map((n) => (
          <div
            key={n.id}
            className="pointer-events-auto flex items-center gap-3 rounded-panel border border-ink-600 bg-ink-850 px-3 py-2 text-sm text-text-primary shadow-lg motion-safe:animate-[augur-enter_160ms_var(--ease-out-quick)]"
          >
            <span className="text-signal-gain">
              <Icon name="check" size={14} />
            </span>
            {n.texte}
            {n.annuler && (
              <button
                type="button"
                onClick={() => {
                  n.annuler?.();
                  retirer(n.id);
                }}
                className="font-semibold text-accent hover:underline"
              >
                {t("Annuler")}
              </button>
            )}
            <button type="button" onClick={() => retirer(n.id)} className="text-text-subtle hover:text-text-primary" aria-label={t("Fermer")}>
              ×
            </button>
          </div>
        ))}
      </div>
    </NotificationsContext.Provider>
  );
}

/** `notifier(texte, annuler?)` : affiche une notification (texte déjà traduit). */
export function useNotifier() {
  return useContext(NotificationsContext);
}

/**
 * Suppression différée : l'élément disparaît tout de suite, la suppression réelle a lieu à la fin
 * de la notification, sauf si le joueur clique sur « Annuler ».
 */
export function useSuppressionDifferee<T>(supprimer: (x: T) => Promise<void>) {
  const notifier = useNotifier();
  const [masques, setMasques] = useState<Set<T>>(new Set());
  const demander = useCallback(
    (x: T, texte: string) => {
      setMasques((m) => new Set(m).add(x));
      const timer = setTimeout(() => {
        void supprimer(x).finally(() =>
          setMasques((m) => {
            const n = new Set(m);
            n.delete(x);
            return n;
          }),
        );
      }, DUREE_NOTIFICATION);
      notifier(texte, () => {
        clearTimeout(timer);
        setMasques((m) => {
          const n = new Set(m);
          n.delete(x);
          return n;
        });
      });
    },
    [notifier, supprimer],
  );
  return { masques, demander };
}

/** Demande à la fenêtre principale d'afficher une page (écouté par main.tsx). */
export const EVENEMENT_OUVRIR_PAGE = "augur:ouvrir-page";
export function ouvrirPage(page: string) {
  window.dispatchEvent(new CustomEvent(EVENEMENT_OUVRIR_PAGE, { detail: page }));
}

/** Message vert après une action ; après « Suivre dans la Forge », un lien vers la page Forge. */
export function InfoAction({ texte }: { texte: string }) {
  const suivi = texte === t("Plan suivi dans la Forge : copie l'objet en jeu (Ctrl+Alt+C) et l'overlay donne l'étape suivante.");
  return (
    <p className="text-xs text-signal-gain">
      {texte}
      {suivi && (
        <>
          {" "}
          <button type="button" onClick={() => ouvrirPage("forge")} className="font-semibold underline hover:text-text-primary">
            {t("Ouvrir la Forge")}
          </button>
        </>
      )}
    </p>
  );
}
