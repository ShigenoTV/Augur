/**
 * Premier lancement guidé (idée n°6 du 29/12/2026) : ce qu'il reste à régler pour
 * qu'Augur serve en jeu, une étape par ligne avec un bouton qui y mène. La carte
 * disparaît quand tout est fait, ou quand le joueur la masque.
 */
import { Icon, t } from "@augur/ui";
import { useEffect, useState } from "react";
import { commands, isTauri, on, type CharacterInfo, type ClientLogStatus, type Game, type Settings } from "../bridge";
import { summarizeClientLog } from "./clientLog";
import { ligueDuJeu } from "./game";

const CLE_MASQUEE = "augur.bienvenue.masquee";

function masqueeAuDepart(): boolean {
  try {
    return localStorage.getItem(CLE_MASQUEE) === "1";
  } catch {
    return false;
  }
}

/** Étapes de la carte, dans l'ordre (pure, pour les tests). */
export function etapesBienvenue({
  journalTrouve,
  personnage,
  ligue,
}: {
  journalTrouve: boolean;
  personnage: boolean;
  ligue: string;
}): { id: "journal" | "personnage" | "ligue"; fait: boolean; titre: string; detail: string }[] {
  return [
    {
      id: "journal",
      fait: journalTrouve,
      titre: t("Journal du jeu trouvé"),
      detail: journalTrouve
        ? t("Augur suit tes changements de zone (Atlas Ledger, suivi d'XP).")
        : t("Lance le jeu ou indique où se trouve Client.txt."),
    },
    {
      id: "personnage",
      fait: personnage,
      titre: t("Personnage importé"),
      detail: personnage
        ? t("L'overlay compare chaque objet copié à ton équipement.")
        : t("Colle le code Path of Building de ton personnage : l'overlay comparera chaque objet copié."),
    },
    {
      id: "ligue",
      fait: true,
      titre: t("Ligue : {ligue}", { ligue }),
      detail: t("Les cotes et les prix viennent de cette ligue. Change-la dans Réglages si besoin."),
    },
  ];
}

/** Carte « Pour bien démarrer », en haut de Copilot tant qu'il reste une étape. */
export function Bienvenue({
  game,
  clientLog,
  settings,
  onEtape,
}: {
  game: Game;
  clientLog: ClientLogStatus | null;
  settings: Settings | null;
  /** Mène à l'étape (carte des Réglages, carte du personnage). */
  onEtape: (id: "journal" | "personnage" | "ligue") => void;
}) {
  const [masquee, setMasquee] = useState(masqueeAuDepart);
  const [perso, setPerso] = useState<CharacterInfo | null | undefined>(undefined);

  useEffect(() => {
    if (!isTauri()) return;
    setPerso(undefined);
    void commands
      .getCharacter()
      .then(setPerso)
      .catch(() => setPerso(null));
    const unlisten = on.characterChanged(setPerso);
    return () => void unlisten.then((f) => f());
  }, [game]);

  // Hors de l'application, ou avant de savoir : rien à montrer.
  if (masquee || !isTauri() || perso === undefined || !settings) return null;
  const etapes = etapesBienvenue({
    journalTrouve: summarizeClientLog(clientLog).ok,
    personnage: perso !== null,
    ligue: ligueDuJeu(settings),
  });
  const restantes = etapes.filter((e) => !e.fait).length;
  if (restantes === 0) return null;

  const masquer = () => {
    setMasquee(true);
    try {
      localStorage.setItem(CLE_MASQUEE, "1");
    } catch {
      // Stockage indisponible : masquée jusqu'au prochain lancement.
    }
  };

  return (
    <section className="rounded-panel border border-accent/40 bg-accent/5 p-4" aria-label={t("Pour bien démarrer")}>
      <div className="mb-3 flex items-center gap-2">
        <h2 className="text-xs font-semibold uppercase tracking-wider text-accent">{t("Pour bien démarrer")}</h2>
        <span className="text-xs text-text-subtle">
          {t("{n} sur {total} fait", { n: etapes.length - restantes, total: etapes.length })}
        </span>
        <button type="button" onClick={masquer} className="ml-auto text-xs text-text-subtle hover:text-text-primary">
          {t("Masquer")}
        </button>
      </div>
      <ol className="space-y-2 text-sm">
        {etapes.map((e) => (
          <li key={e.id} className="flex items-start gap-3">
            <span className={`mt-0.5 ${e.fait ? "text-signal-gain" : "text-text-subtle"}`}>
              <Icon name={e.fait ? "check" : "flat"} size={14} />
            </span>
            <span className="min-w-0 flex-1">
              <span className={e.fait ? "text-text-muted" : "font-semibold text-text-primary"}>{e.titre}</span>
              <span className="block text-xs text-text-subtle">{e.detail}</span>
            </span>
            {!e.fait && (
              <button
                type="button"
                onClick={() => onEtape(e.id)}
                className="shrink-0 rounded-chip bg-accent px-2.5 py-1 text-xs font-semibold text-accent-ink hover:bg-accent-strong"
              >
                {e.id === "journal" ? t("Trouver Client.txt") : t("Importer")}
              </button>
            )}
          </li>
        ))}
      </ol>
      <p className="mt-3 text-xs text-text-subtle">
        {t("Le jeu doit être en mode « fenêtré sans bordure » pour que l'overlay s'affiche par-dessus.")}
      </p>
    </section>
  );
}
