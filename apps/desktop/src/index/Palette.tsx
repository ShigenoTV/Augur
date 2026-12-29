/**
 * Palette de commandes (idée n°1 du 29/12/2026) : Ctrl+K, on tape « ligue », « forge »,
 * « importer » et on y va. Flèches pour choisir, Entrée pour lancer, Échap pour fermer.
 */
import { t } from "@augur/ui";
import { useEffect, useMemo, useRef, useState } from "react";
import { correspondAuFiltre } from "./ForgeCard";

export type CommandePalette = {
  id: string;
  /** Libellé affiché (déjà traduit). */
  nom: string;
  /** Groupe affiché à droite (déjà traduit) : Page, Réglage, Action… */
  groupe: string;
  /** Mots cherchés en plus du libellé (synonymes, anglais). */
  mots?: string;
  lancer: () => void;
};

/**
 * Commandes qui correspondent à la recherche : celles dont le nom correspond d'abord, puis celles
 * trouvées par leur groupe ou leurs mots, chacune dans l'ordre de la liste (pure, pour les tests).
 */
export function filtrerCommandes(commandes: CommandePalette[], recherche: string): CommandePalette[] {
  if (!recherche.trim()) return commandes;
  const parNom = commandes.filter((c) => correspondAuFiltre(c.nom, recherche));
  const autres = commandes.filter(
    (c) => !parNom.includes(c) && correspondAuFiltre(`${c.nom} ${c.groupe} ${c.mots ?? ""}`, recherche),
  );
  return [...parNom, ...autres];
}

export function Palette({ ouverte, commandes, onFermer }: { ouverte: boolean; commandes: CommandePalette[]; onFermer: () => void }) {
  const [recherche, setRecherche] = useState("");
  const [choix, setChoix] = useState(0);
  const champ = useRef<HTMLInputElement>(null);
  const liste = useMemo(() => filtrerCommandes(commandes, recherche), [commandes, recherche]);

  useEffect(() => {
    if (!ouverte) return;
    setRecherche("");
    setChoix(0);
    setTimeout(() => champ.current?.focus(), 0);
  }, [ouverte]);

  useEffect(() => setChoix(0), [recherche]);

  if (!ouverte) return null;

  const lancer = (c: CommandePalette | undefined) => {
    if (!c) return;
    onFermer();
    c.lancer();
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-start justify-center bg-ink-950/70 pt-24"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onFermer();
      }}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-label={t("Palette de commandes")}
        className="w-[520px] overflow-hidden rounded-panel border border-ink-600 bg-ink-900 shadow-lg motion-safe:animate-[augur-enter_140ms_var(--ease-out-quick)]"
      >
        <input
          ref={champ}
          autoFocus
          value={recherche}
          onChange={(e) => setRecherche(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Escape") {
              e.preventDefault();
              onFermer();
            } else if (e.key === "ArrowDown") {
              e.preventDefault();
              setChoix((i) => Math.min(liste.length - 1, i + 1));
            } else if (e.key === "ArrowUp") {
              e.preventDefault();
              setChoix((i) => Math.max(0, i - 1));
            } else if (e.key === "Enter") {
              e.preventDefault();
              lancer(liste[choix]);
            }
          }}
          placeholder={t("Aller à une page, un réglage, une action…")}
          aria-label={t("Rechercher une commande")}
          className="w-full border-b border-ink-700 bg-transparent px-4 py-3 text-sm text-text-primary placeholder:text-text-subtle focus:outline-none"
        />
        <ul className="max-h-80 overflow-y-auto py-1" role="listbox">
          {liste.length === 0 && <li className="px-4 py-2 text-sm text-text-subtle">{t("Rien ne correspond.")}</li>}
          {liste.map((c, i) => (
            <li key={c.id} role="option" aria-selected={i === choix}>
              <button
                type="button"
                onMouseEnter={() => setChoix(i)}
                onClick={() => lancer(c)}
                className={`flex w-full items-center justify-between gap-3 px-4 py-1.5 text-left text-sm ${
                  i === choix ? "bg-ink-800 text-text-primary" : "text-text-muted"
                }`}
              >
                <span>{c.nom}</span>
                <span className="text-xs text-text-subtle">{c.groupe}</span>
              </button>
            </li>
          ))}
        </ul>
        <p className="border-t border-ink-700 px-4 py-1.5 text-[11px] text-text-subtle">
          {t("↑ ↓ pour choisir · Entrée pour lancer · Échap pour fermer")}
        </p>
      </div>
    </div>
  );
}
