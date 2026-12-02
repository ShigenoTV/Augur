import { useSyncExternalStore } from "react";
import { EN } from "./i18n-en";

/**
 * Langue de l'interface (réglage « Langue de l'interface »). Seuls les textes
 * de l'appli changent : les noms de mods, d'objets et de monnaies du jeu
 * restent en anglais, comme dans le jeu, et le parseur n'est pas concerné.
 *
 * Les textes sont écrits en français dans le code et passent par `t()` :
 * la phrase française sert de clé au dictionnaire anglais (`i18n-en.ts`).
 * Une phrase sans traduction reste en français plutôt que de casser l'écran.
 */
export type Langue = "fr" | "en";

export const LANGUES: { id: Langue; nom: string }[] = [
  { id: "fr", nom: "Français" },
  { id: "en", nom: "English" },
];

let langue: Langue = "fr";
const abonnes = new Set<() => void>();

export function getLangue(): Langue {
  return langue;
}

export function setLangue(l: Langue | string | undefined | null): void {
  const suivante: Langue = l === "en" ? "en" : "fr";
  if (suivante === langue) return;
  langue = suivante;
  if (typeof document !== "undefined") document.documentElement.lang = suivante;
  for (const f of abonnes) f();
}

function abonner(f: () => void): () => void {
  abonnes.add(f);
  return () => abonnes.delete(f);
}

/**
 * À appeler en haut de chaque fenêtre : la fenêtre se redessine quand la
 * langue change (aucun composant n'est mémoïsé, tout l'arbre suit).
 */
export function useLangue(): Langue {
  return useSyncExternalStore(abonner, getLangue, getLangue);
}

/** Locale des nombres et des dates (« 1 234,5 » ou « 1,234.5 »). */
export function locale(): string {
  return langue === "en" ? "en-US" : "fr-FR";
}

type Vars = Record<string, string | number>;

/** Texte de l'interface dans la langue choisie. `{nom}` est remplacé par `vars.nom`. */
export function t(fr: string, vars?: Vars): string {
  const texte = langue === "en" ? (EN[fr] ?? fr) : fr;
  if (!vars) return texte;
  return texte.replace(/\{(\w+)\}/g, (m, k: string) => (k in vars ? String(vars[k]) : m));
}

/** Choix singulier / pluriel (les deux formes passent par `t()`). */
export function tn(n: number, un: string, plusieurs: string, vars?: Vars): string {
  const pluriel = langue === "en" ? Math.abs(n) !== 1 : Math.abs(n) >= 2;
  return t(pluriel ? plusieurs : un, { n, ...vars });
}

/**
 * Marque un texte français rangé dans une constante (tableau de libellés…) :
 * il est traduit au moment de l'affichage par `t(variable)`. Ne change rien.
 */
export function nt(fr: string): string {
  return fr;
}
