/**
 * « Signaler un bug » : options du modèle de ticket et texte du diagnostic joint.
 * Les options doivent rester identiques à celles de .github/ISSUE_TEMPLATE/bug-beta.yml, et leur
 * traduction anglaise à celles de bug-en.yml (ticket ouvert dans la langue de l'interface).
 */
import { t } from "@augur/ui";

export const MODULES_BUG = [
  "Installation ou SmartScreen / antivirus",
  "Overlay (Ctrl+C sur un objet)",
  "Objet mal lu ou « Objet non reconnu »",
  "Personnage (import Path of Building)",
  "Forge",
  "Session de mesures",
  "Atlas Ledger",
  "Coffres",
  "Réglages",
  "Mises à jour",
  "Autre",
] as const;

/** Lignes du journal jointes au ticket (la copie du diagnostic garde tout le journal). */
export const LIGNES_JOURNAL_TICKET = 15;

/** Texte joint au ticket : résumé technique puis les dernières lignes du journal. */
export function diagnosticTicket(resume: string, journal: string[]): string {
  const fin = journal.slice(-LIGNES_JOURNAL_TICKET);
  return fin.length ? `${resume}\n\n${t("Journal (dernières lignes) :")}\n${fin.join("\n")}` : resume;
}

/** Message d'erreur si le formulaire est incomplet, sinon null. */
export function champManquant(f: { titre: string; etapes: string; attendu: string }): string | null {
  if (!f.titre.trim()) return t("Donne un titre court au bug.");
  if (!f.etapes.trim()) return t("Décris ce que tu as fait.");
  if (!f.attendu.trim()) return t("Décris ce qui s'est passé.");
  return null;
}

/** Message affiché après l'ouverture du ticket dans le navigateur. */
export function messageTicket(r: { truncated: boolean; copied: boolean }): string {
  if (!r.copied) {
    return r.truncated
      ? t("Ticket ouvert dans ton navigateur. Le texte était trop long et a été raccourci : complète-le avant de cliquer sur « Create ».")
      : t("Ticket ouvert dans ton navigateur : relis-le, ajoute une capture si besoin, puis clique sur « Create ».");
  }
  return r.truncated
    ? t("Ticket ouvert dans ton navigateur. Le texte était trop long et a été raccourci. Le rapport complet est aussi dans ton presse-papiers : si une case est vide ou raccourcie (ou si GitHub n'affiche qu'une description vide), colle-le avec Ctrl+V, puis clique sur « Create ».")
    : t("Ticket ouvert dans ton navigateur. Le rapport complet est aussi dans ton presse-papiers : si une case est vide ou raccourcie (ou si GitHub n'affiche qu'une description vide), colle-le avec Ctrl+V, puis clique sur « Create ».");
}

/** Options du menu « Quelle partie d'Augur ? » : identiques à .github/ISSUE_TEMPLATE/idee.yml (idea-en.yml en anglais). */
export const MODULES_IDEE = [
  "Overlay (Ctrl+C sur un objet)",
  "Personnage (import Path of Building)",
  "Forge",
  "Atlas Ledger",
  "Coffres",
  "Prix et recherche sur le trade",
  "Outils (session de mesures, banc d'essai)",
  "Réglages",
  "Nouvelle fonction",
  "Autre",
] as const;

/** Message d'erreur si l'idée est incomplète, sinon null. */
export function ideeManquante(f: { titre: string; idee: string }): string | null {
  if (!f.titre.trim()) return t("Donne un titre court à ton idée.");
  if (!f.idee.trim()) return t("Décris ton idée.");
  return null;
}

/** Message affiché après l'ouverture du ticket d'idée. */
export function messageIdee(r: { copied: boolean }): string {
  return r.copied
    ? t("Ticket ouvert dans ton navigateur : relis-le, puis clique sur « Create ». Ton idée est aussi dans le presse-papiers si une case est vide (Ctrl+V).")
    : t("Ticket ouvert dans ton navigateur : relis-le, puis clique sur « Create ».");
}
