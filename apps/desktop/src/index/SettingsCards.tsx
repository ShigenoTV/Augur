import { getLangue, Kbd, LANGUES, nt, setLangue, StatePanel, t, type Langue } from "@augur/ui";
import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import {
  COMMANDES_MAX,
  COMMANDES_PAR_DEFAUT,
  commands,
  DEMARRAGES,
  COTE_MARGE_MAX,
  COTE_PAR_DEFAUT,
  VENDEURS,
  VENDEURS_LIBELLES,
  DEFAULT_LEAGUE,
  isAppError,
  isTauri,
  on,
  OVERLAY_PAR_DEFAUT,
  OVERLAY_SCALE_MAX,
  OVERLAY_SCALE_MIN,
  type AutoStart,
  type ChatCommand,
  type OverlaySettings,
  type PriceCheckSettings,
  type Settings,
  type ShortcutSettings,
} from "../bridge";
import { useVueArbre, type VueArbre } from "./arbreForge";
import { jeuActif, ligueDuJeu, ligueParDefaut } from "./game";
import { afficherRaccourci, lireTouche, SHORTCUTS_PAR_DEFAUT } from "./shortcuts";

const champ =
  "min-w-0 rounded-chip border border-ink-700 bg-ink-950 px-2 py-1.5 text-sm text-text-primary placeholder:text-text-subtle";
const btnSecondary = "rounded-chip border border-ink-600 px-3 py-1.5 text-sm text-text-muted hover:bg-ink-800 disabled:opacity-50";

const message = (err: unknown) => (isAppError(err) ? err.message : String(err));

/** Ligues proposées si poe.ninja ne répond pas. */
const LIGUES_SECOURS = [DEFAULT_LEAGUE, "Standard"];

/** Liste déroulante : ligues de poe.ninja, plus la ligue enregistrée si elle n'y est plus. */
export function optionsLigues(poeNinja: string[] | null, actuelle: string, secours: string[] = LIGUES_SECOURS): string[] {
  const liste = poeNinja && poeNinja.length > 0 ? [...poeNinja] : [...secours];
  if (!liste.includes(actuelle)) liste.unshift(actuelle);
  return liste;
}

/**
 * Langue de l'interface : seuls les textes d'Augur changent. Les noms de mods,
 * d'objets et de monnaies restent en anglais, comme dans le jeu.
 */
export function LangueCard({ settings, onSettings }: { settings: Settings | null; onSettings: (s: Settings) => void }) {
  const [error, setError] = useState<string | null>(null);
  const actuelle: Langue = settings?.language ?? getLangue();

  async function choisir(l: Langue) {
    setError(null);
    // Hors application (navigateur de développement) : la langue change localement.
    if (!isTauri()) return setLangue(l);
    try {
      onSettings(await commands.setLanguage(l));
      setLangue(l);
    } catch (err) {
      setError(message(err));
    }
  }

  return (
    <div className="space-y-3 text-sm">
      <div role="radiogroup" aria-label={t("Langue de l'interface")} className="flex gap-2">
        {LANGUES.map((l) => {
          const actif = actuelle === l.id;
          return (
            <button
              key={l.id}
              type="button"
              role="radio"
              aria-checked={actif}
              disabled={isTauri() && !settings}
              onClick={() => !actif && void choisir(l.id)}
              className={`rounded-chip border px-3 py-1.5 text-sm disabled:opacity-50 ${actif ? "border-accent bg-accent text-accent-ink" : "border-ink-600 text-text-primary hover:bg-ink-800"}`}
            >
              {l.nom}
            </button>
          );
        })}
      </div>
      <p className="text-xs text-text-subtle">
        {t("Change les textes d'Augur (fenêtre, overlay, bandeau). Les noms de mods, d'objets et de monnaies restent en anglais, comme dans le jeu.")}
      </p>
      {error && (
        <StatePanel icon="alert" title={t("Réglage non enregistré")} variant="warn">
          {t(error)}
        </StatePanel>
      )}
    </div>
  );
}

/** Libellé et explication de chaque démarrage automatique. */
const DEMARRAGE_TEXTES: Record<AutoStart, { titre: string; aide: string }> = {
  off: {
    titre: nt("Désactivé"),
    aide: nt("Augur démarre seulement quand tu le lances."),
  },
  windows: {
    titre: nt("Avec Windows"),
    aide: nt("Augur démarre à l'ouverture de la session Windows, réduit dans la zone de notification (près de l'horloge), prêt tout de suite."),
  },
  game: {
    titre: nt("Au lancement du jeu"),
    aide: nt("Augur démarre aussi avec Windows, mais en veille dans la zone de notification : Path of Building n'est démarré qu'à l'ouverture du jeu. Windows ne peut pas lancer une application au démarrage d'un jeu sans droits administrateur, d'où cette veille légère."),
  },
};

/** Démarrage automatique d'Augur : écrit dans Windows par le cœur Rust (onglet « Démarrage » du Gestionnaire des tâches). */
export function AutoStartCard({ settings, onSettings }: { settings: Settings | null; onSettings: (s: Settings) => void }) {
  const [error, setError] = useState<string | null>(null);
  const actuel: AutoStart = settings?.autostart ?? "off";

  async function choisir(mode: AutoStart) {
    setError(null);
    try {
      onSettings(await commands.setAutostart(mode));
    } catch (err) {
      setError(message(err));
    }
  }

  return (
    <div className="space-y-3 text-sm">
      <div role="radiogroup" aria-label={t("Démarrage automatique")} className="space-y-2">
        {DEMARRAGES.map((mode) => (
          <label key={mode} className="flex items-start gap-2 text-text-muted">
            <input
              type="radio"
              name="demarrage-auto"
              checked={actuel === mode}
              disabled={!settings}
              onChange={() => void choisir(mode)}
              className="mt-1 accent-[var(--color-accent)]"
            />
            <span>
              {t(DEMARRAGE_TEXTES[mode].titre)}
              <span className="block text-xs text-text-subtle">{t(DEMARRAGE_TEXTES[mode].aide)}</span>
            </span>
          </label>
        ))}
      </div>
      <p className="text-xs text-text-subtle">
        {t("Lancé à la main, Augur ouvre toujours sa fenêtre. L'icône de notification la rouvre à tout moment. La désinstallation retire le démarrage automatique.")}
      </p>
      {error && (
        <StatePanel icon="alert" title={t("Réglage non enregistré")} variant="warn">
          {t(error)}
        </StatePanel>
      )}
    </div>
  );
}

/** Ligue des prix utilisée pour les prix de la Forge, choisie dans une liste. */
export function LeagueCard({ settings, onSettings }: { settings: Settings | null; onSettings: (s: Settings) => void }) {
  const [ligues, setLigues] = useState<string[] | null>(null);
  const [horsLigne, setHorsLigne] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [info, setInfo] = useState<string | null>(null);
  const game = jeuActif(settings);
  const actuelle = ligueDuJeu(settings);
  const parDefaut = ligueParDefaut(game);

  // La liste dépend du jeu actif (poe.ninja a une liste par jeu).
  useEffect(() => {
    if (!isTauri() || !settings) return;
    setLigues(null);
    setHorsLigne(false);
    commands
      .getLeagues()
      .then(setLigues)
      .catch(() => setHorsLigne(true));
  }, [game, settings === null]);

  async function choisir(league: string) {
    setError(null);
    setInfo(null);
    try {
      onSettings(await commands.setLeague(league === parDefaut ? null : league));
      setInfo(
        game === "poe1"
          ? t("Ligue PoE 1 enregistrée.")
          : t("Ligue enregistrée. Actualise les prix dans la Forge pour charger son relevé."),
      );
    } catch (err) {
      setError(message(err));
    }
  }

  return (
    <div className="space-y-3 text-sm">
      <p className="text-text-muted">
        {game === "poe1"
          ? t("Ligue de PoE 1 : elle servira aux prix et à la recherche sur le site de trade.")
          : t("Les prix des devises et de la Forge sont relevés pour cette ligue.")}
      </p>
      <select
        value={actuelle}
        disabled={!settings}
        onChange={(e) => void choisir(e.target.value)}
        aria-label={t("Ligue souhaitée")}
        className={`${champ} w-64 disabled:opacity-50`}
      >
        {optionsLigues(ligues, actuelle, game === "poe1" ? [parDefaut] : LIGUES_SECOURS).map((l) => (
          <option key={l} value={l}>
            {l}
            {l === parDefaut ? ` ${t("(par défaut)")}` : ""}
          </option>
        ))}
      </select>
      {horsLigne && (
        <p className="text-xs text-text-subtle">{t("Liste des ligues indisponible : liste réduite, réessaie plus tard.")}</p>
      )}
      {info && <p className="text-xs text-signal-gain">{info}</p>}
      {error && (
        <StatePanel icon="alert" title={t("Ligue non enregistrée")} variant="warn">
          {t(error)}
        </StatePanel>
      )}
    </div>
  );
}

type DeviseRecherche = "exalt" | "chaos" | "divine";

/** Devise et montant du budget de recherche (Alt+U) du jeu actif. */
export function budgetDuJeu(settings: Settings | null): { montant: number | null; devise: DeviseRecherche } {
  if (!settings) return { montant: null, devise: "exalt" };
  if (settings.game === "poe1") {
    return {
      montant: settings.poe1.upgradeBudget ?? null,
      devise: settings.poe1.upgradeBudgetCurrency === "divine" ? "divine" : "chaos",
    };
  }
  const d = settings.upgradeBudgetCurrency;
  return { montant: settings.upgradeBudget, devise: d === "chaos" || d === "divine" ? d : "exalt" };
}

const NOM_DEVISE = { exalt: nt("exalts"), chaos: nt("chaos"), divine: nt("divines") } as const;

export function UpgradeBudgetCard({ settings, onSettings }: { settings: Settings | null; onSettings: (s: Settings) => void }) {
  const [saisie, setSaisie] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [info, setInfo] = useState<string | null>(null);
  const actuel = budgetDuJeu(settings);
  const poe1 = settings?.game === "poe1";
  const [choix, setChoix] = useState<DeviseRecherche | null>(null);
  const devise = choix ?? actuel.devise;
  const devises: DeviseRecherche[] = poe1 ? ["chaos", "divine"] : ["exalt", "chaos", "divine"];
  const valeur = saisie ?? (actuel.montant ? String(actuel.montant) : "");

  async function choisirMode(cible: boolean) {
    setError(null);
    setInfo(null);
    try {
      onSettings(await commands.setUpgradeSearchTarget(cible));
      setInfo(cible ? t("Alt+U cherchera l'objet de ta cible.") : t("Alt+U cherchera mieux que ton objet."));
    } catch (err) {
      setError(message(err));
    }
  }

  async function enregistrer() {
    setError(null);
    setInfo(null);
    const texte = valeur.trim();
    const budget = texte === "" ? null : Number(texte);
    if (budget !== null && (!Number.isInteger(budget) || budget < 0)) {
      setError(t("Indique un nombre entier de {devise}, ou laisse vide pour chercher sans limite.", { devise: t(NOM_DEVISE[devise]) }));
      return;
    }
    try {
      onSettings(await commands.setUpgradeBudget(budget || null, devise));
      setSaisie(null);
      setChoix(null);
      setInfo(
        budget
          ? t("Budget enregistré : {n} {devise} au plus.", { n: budget, devise: t(NOM_DEVISE[devise]) })
          : t("Recherche sans limite de prix."),
      );
    } catch (err) {
      setError(message(err));
    }
  }

  return (
    <div className="space-y-3 text-sm">
      <p className="text-text-muted">
        {t("Prix maximum des objets proposés par la recherche d'upgrades (sur le site de trade, dans la ligue souhaitée).")}
      </p>
      <div className="flex items-center gap-2">
        <input
          inputMode="numeric"
          value={valeur}
          disabled={!settings}
          onChange={(e) => setSaisie(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && void enregistrer()}
          placeholder={t("sans limite")}
          aria-label={t("Budget en {devise}", { devise: t(NOM_DEVISE[devise]) })}
          className={`${champ} w-32 disabled:opacity-50`}
        />
        <select
          value={devise}
          onChange={(e) => setChoix(e.target.value as DeviseRecherche)}
          aria-label={t("Devise du budget")}
          className={champ}
        >
          {devises.map((d) => (
            <option key={d} value={d}>
              {t(NOM_DEVISE[d])}
            </option>
          ))}
        </select>
        <button type="button" onClick={() => void enregistrer()} disabled={!settings} className={btnSecondary}>
          {t("Enregistrer")}
        </button>
      </div>
      <div className="space-y-1 pt-1">
        <p className="text-text-muted">{t("Ce que cherche le raccourci de recherche (Alt+U par défaut) :")}</p>
        <div role="radiogroup" aria-label={t("Mode de la recherche d'upgrades")} className="flex gap-2">
          {(
            [
              [false, nt("Mieux que mon objet")],
              [true, nt("L'objet de ma cible")],
            ] as const
          ).map(([cible, nom]) => {
            const actif = (settings?.upgradeSearchTarget ?? false) === cible;
            return (
              <button
                key={nom}
                type="button"
                role="radio"
                aria-checked={actif}
                disabled={!settings}
                onClick={() => void choisirMode(cible)}
                className={`rounded-chip border px-3 py-1.5 text-sm disabled:opacity-50 ${actif ? "border-accent bg-accent text-accent-ink" : "border-ink-600 text-text-primary hover:bg-ink-800"}`}
              >
                {t(nom)}
              </button>
            );
          })}
        </div>
        <p className="text-xs text-text-subtle">
          {t("« L'objet de ma cible » cherche l'objet du personnage cible pour l'emplacement de l'objet copié (l'unique, ou ses mods à 80 % de leur valeur). Sans objet cible à cet emplacement, Alt+U cherche mieux que ton objet.")}
        </p>
      </div>
      {info && <p className="text-xs text-signal-gain">{info}</p>}
      {error && (
        <StatePanel icon="alert" title={t("Réglage non enregistré")} variant="warn">
          {t(error)}
        </StatePanel>
      )}
    </div>
  );
}

type Champ = Exclude<keyof ShortcutSettings, "version">;

const LIGNES: { id: Champ; action: string }[] = [
  { id: "closeOverlay", action: nt("Fermer l'overlay") },
  { id: "upgradeSearch", action: nt("Chercher un meilleur objet (recherche de trade pondérée)") },
  { id: "priceCheck", action: nt("Coter l'objet survolé, sans Ctrl+C (cote seule)") },
  { id: "calculator", action: nt("Ouvrir ou fermer la calculatrice") },
];

/** Raccourcis de l'overlay : Échap, Alt+U et Alt+D modifiables, Ctrl+C et Ctrl+Alt+C fixés par le jeu. */
export function ShortcutsCard({ settings, onSettings }: { settings: Settings | null; onSettings: (s: Settings) => void }) {
  const [capture, setCapture] = useState<Champ | null>(null);
  const [error, setError] = useState<string | null>(null);
  const actuels = { ...SHORTCUTS_PAR_DEFAUT, ...settings?.shortcuts };
  const parDefaut = LIGNES.every((l) => actuels[l.id] === SHORTCUTS_PAR_DEFAUT[l.id]);

  async function save(shortcuts: ShortcutSettings) {
    setError(null);
    try {
      onSettings(await commands.setShortcuts(shortcuts));
    } catch (err) {
      setError(message(err));
    }
  }

  function onKeyDown(champ: Champ, e: KeyboardEvent) {
    if (capture !== champ) return;
    e.preventDefault();
    e.stopPropagation();
    const touche = lireTouche(e.nativeEvent);
    if (!touche) return;
    setCapture(null);
    void save({ ...actuels, [champ]: touche });
  }

  return (
    <div className="space-y-3 text-sm">
      <ul className="divide-y divide-ink-800">
        <li className="flex items-center gap-3 py-2">
          <span className="flex-1 text-text-muted">{t("Ouvrir l'overlay sur un objet")}</span>
          <Kbd>Ctrl+C</Kbd>
          <span className="w-28 text-right text-xs text-text-subtle">{t("fixé par le jeu")}</span>
        </li>
        <li className="flex items-center gap-3 py-2">
          <span className="flex-1 text-text-muted">{t("Prochaine étape du plan Forge")}</span>
          <Kbd>Ctrl+Alt+C</Kbd>
          <span className="w-28 text-right text-xs text-text-subtle">{t("fixé par le jeu")}</span>
        </li>
        {LIGNES.map((l) => (
          <li key={l.id} className="flex items-center gap-3 py-2">
            <span className="flex-1 text-text-muted">{t(l.action)}</span>
            {capture === l.id ? (
              <span className="text-xs text-accent">{t("Tape la combinaison…")}</span>
            ) : (
              <Kbd>{afficherRaccourci(actuels[l.id])}</Kbd>
            )}
            <button
              type="button"
              disabled={!settings}
              onClick={() => {
                setError(null);
                setCapture(capture === l.id ? null : l.id);
              }}
              onKeyDown={(e) => onKeyDown(l.id, e)}
              onBlur={() => setCapture((c) => (c === l.id ? null : c))}
              className={`${btnSecondary} w-28`}
            >
              {capture === l.id ? t("Annuler") : t("Modifier")}
            </button>
          </li>
        ))}
      </ul>
      <div className="flex items-center gap-3">
        <p className="flex-1 text-xs text-text-subtle">
          {t("Ces touches ne sont prises au jeu que pendant l'affichage de l'overlay. Ajoute Ctrl ou Alt à une lettre (Échap et F1 à F12 peuvent rester seuls).")}
        </p>
        {!parDefaut && (
          <button type="button" onClick={() => void save(SHORTCUTS_PAR_DEFAUT)} className={btnSecondary}>
            {t("Raccourcis par défaut")}
          </button>
        )}
      </div>
      {error && (
        <StatePanel icon="alert" title={t("Raccourci refusé")} variant="warn">
          {t(error)}
        </StatePanel>
      )}
    </div>
  );
}

/** Commandes de chat sur une touche (« /hideout » sur F5…), comme Exiled Exchange 2. */
export function ChatCommandsCard({ settings, onSettings }: { settings: Settings | null; onSettings: (s: Settings) => void }) {
  const enregistrees = settings?.chatCommands ?? COMMANDES_PAR_DEFAUT;
  const [brouillon, setBrouillon] = useState<ChatCommand[] | null>(null);
  const [capture, setCapture] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [info, setInfo] = useState<string | null>(null);
  const liste = brouillon ?? enregistrees;

  function changer(i: number, change: Partial<ChatCommand>) {
    setInfo(null);
    setBrouillon(liste.map((c, j) => (j === i ? { ...c, ...change } : c)));
  }

  async function enregistrer(nouvelles: ChatCommand[]) {
    setError(null);
    setInfo(null);
    try {
      onSettings(await commands.setChatCommands(nouvelles));
      setBrouillon(null);
      setInfo(t("Commandes enregistrées."));
    } catch (err) {
      setError(message(err));
    }
  }

  function onKeyDown(i: number, e: KeyboardEvent) {
    if (capture !== i) return;
    e.preventDefault();
    e.stopPropagation();
    const touche = lireTouche(e.nativeEvent);
    if (!touche) return;
    setCapture(null);
    changer(i, { hotkey: touche });
  }

  return (
    <div className="space-y-3 text-sm">
      <p className="text-text-muted">
        {t("Une touche envoie une commande dans le chat du jeu (une seule par appui). « @last » au début ou à la fin vise le dernier joueur en message privé. Aucune touche n'est attribuée par défaut.")}
      </p>
      <ul className="divide-y divide-ink-800">
        {liste.map((c, i) => (
          <li key={i} className="flex flex-wrap items-center gap-2 py-2">
            <input
              value={c.text}
              onChange={(e) => changer(i, { text: e.target.value })}
              aria-label={t("Commande")}
              maxLength={200}
              className={`${champ} flex-1`}
            />
            {capture === i ? (
              <span className="text-xs text-accent">{t("Tape la combinaison…")}</span>
            ) : c.hotkey ? (
              <Kbd>{afficherRaccourci(c.hotkey)}</Kbd>
            ) : (
              <span className="text-xs text-text-subtle">{t("sans touche")}</span>
            )}
            <button
              type="button"
              disabled={!settings}
              onClick={() => {
                setError(null);
                setCapture(capture === i ? null : i);
              }}
              onKeyDown={(e) => onKeyDown(i, e)}
              onBlur={() => setCapture((x) => (x === i ? null : x))}
              className={btnSecondary}
            >
              {capture === i ? t("Annuler") : t("Touche")}
            </button>
            {c.hotkey && (
              <button type="button" onClick={() => changer(i, { hotkey: "" })} className={btnSecondary}>
                {t("Sans touche")}
              </button>
            )}
            <label className="flex items-center gap-1 text-xs text-text-muted">
              <input
                type="checkbox"
                checked={c.send}
                onChange={(e) => changer(i, { send: e.target.checked })}
                className="accent-[var(--color-accent)]"
              />
              {t("Envoyer")}
            </label>
            <button
              type="button"
              onClick={() => {
                setInfo(null);
                setBrouillon(liste.filter((_, j) => j !== i));
              }}
              className={btnSecondary}
              aria-label={t("Retirer la commande")}
            >
              ×
            </button>
          </li>
        ))}
      </ul>
      <div className="flex flex-wrap items-center gap-2">
        <button
          type="button"
          disabled={liste.length >= COMMANDES_MAX}
          onClick={() => setBrouillon([...liste, { text: "/", hotkey: "", send: true }])}
          className={btnSecondary}
        >
          {t("Ajouter une commande")}
        </button>
        <button type="button" disabled={!settings} onClick={() => void enregistrer(COMMANDES_PAR_DEFAUT)} className={btnSecondary}>
          {t("Commandes par défaut")}
        </button>
        <span className="flex-1" />
        <button
          type="button"
          disabled={!settings || brouillon === null}
          onClick={() => void enregistrer(liste)}
          className={btnSecondary}
        >
          {t("Enregistrer")}
        </button>
      </div>
      <p className="text-xs text-text-subtle">
        {t("Les touches ne sont prises que lorsque le jeu est au premier plan. « Envoyer » décoché : le texte reste dans le chat, à compléter.")}
      </p>
      {info && <p className="text-xs text-text-muted">{info}</p>}
      {error && (
        <StatePanel icon="alert" title={t("Commandes non enregistrées")} variant="warn">
          {t(error)}
        </StatePanel>
      )}
    </div>
  );
}

/** Version compacte, taille et épinglage de l'overlay (communs aux deux jeux). */
export function OverlayCard({ settings, onSettings }: { settings: Settings | null; onSettings: (s: Settings) => void }) {
  const [error, setError] = useState<string | null>(null);
  const actuel: OverlaySettings = settings?.overlay ?? OVERLAY_PAR_DEFAUT;
  const [taille, setTaille] = useState<number | null>(null);
  const affichee = taille ?? actuel.scale;

  // Épinglé ou libéré depuis l'overlay : la case suit.
  const reglages = useRef(settings);
  reglages.current = settings;
  useEffect(() => {
    if (!isTauri()) return;
    const unlisten = on.overlaySettings((overlay) => {
      if (reglages.current) onSettings({ ...reglages.current, overlay });
    });
    return () => void unlisten.then((f) => f());
  }, [onSettings]);

  async function enregistrer(change: () => Promise<Settings>) {
    setError(null);
    try {
      onSettings(await change());
    } catch (err) {
      setError(message(err));
    }
  }
  const affichage = (compact: boolean, scale: number) =>
    void enregistrer(() => commands.setOverlayDisplay(compact, scale)).then(() => setTaille(null));

  return (
    <div className="space-y-3 text-sm">
      <label className="flex items-start gap-2 text-text-muted">
        <input
          type="checkbox"
          checked={actuel.compact}
          disabled={!settings}
          onChange={(e) => affichage(e.target.checked, actuel.scale)}
          className="mt-1 accent-[var(--color-accent)]"
        />
        <span>
          {t("Overlay compact")}
          <span className="block text-xs text-text-subtle">
            {t("Verdict, gain principal, prix et alertes seulement. Le bouton « détails » de l'overlay déplie le reste pour l'objet affiché.")}
          </span>
        </span>
      </label>
      <label className="flex items-start gap-2 text-text-muted">
        <input
          type="checkbox"
          checked={actuel.pinned}
          disabled={!settings}
          onChange={(e) => void enregistrer(() => commands.setOverlayPinned(e.target.checked))}
          className="mt-1 accent-[var(--color-accent)]"
        />
        <span>
          {t("Épingler l'overlay")}
          <span className="block text-xs text-text-subtle">
            {t("Il reste ouvert quand le curseur s'éloigne et garde sa place : glisse son bord du haut pour le déplacer. Les objets copiés suivants s'y affichent. {touche} le ferme. Aussi réglable depuis l'overlay (bouton « épingler »).", { touche: afficherRaccourci(settings?.shortcuts.closeOverlay ?? "Escape") })}
          </span>
        </span>
      </label>
      <label className="flex items-start gap-2 text-text-muted">
        <input
          type="checkbox"
          checked={actuel.ledgerBanner ?? true}
          disabled={!settings}
          onChange={(e) => void enregistrer(() => commands.setLedgerBanner(e.target.checked))}
          className="mt-1 accent-[var(--color-accent)]"
        />
        <span>
          {t("Bandeau Atlas Ledger en jeu")}
          <span className="block text-xs text-text-subtle">
            {t("Pendant une session Atlas Ledger, une ligne fine en haut de l'écran affiche la durée, les maps, le gain et le gain par heure. Les clics la traversent : elle ne gêne pas le jeu. Le gain vient des relevés de coffres faits pendant la session (PoE 1, automatiques toutes les 10 minutes par défaut, réglables dans la carte des coffres) ; sans relevé, le bandeau montre le rythme en maps par heure.")}
          </span>
        </span>
      </label>
      <div className="flex flex-wrap items-center gap-3 text-text-muted">
        <label htmlFor="overlay-taille">{t("Taille")}</label>
        <input
          id="overlay-taille"
          type="range"
          min={OVERLAY_SCALE_MIN}
          max={OVERLAY_SCALE_MAX}
          step={10}
          value={affichee}
          disabled={!settings}
          onChange={(e) => setTaille(Number(e.target.value))}
          onPointerUp={() => taille !== null && affichage(actuel.compact, taille)}
          onKeyUp={() => taille !== null && affichage(actuel.compact, taille)}
          className="w-48 accent-[var(--color-accent)]"
        />
        <span className="w-12 tabular-nums text-text-primary">{affichee} %</span>
        {affichee !== 100 && (
          <button type="button" onClick={() => affichage(actuel.compact, 100)} className={btnSecondary}>
            {t("Taille d'origine")}
          </button>
        )}
      </div>
      {error && (
        <StatePanel icon="alert" title={t("Réglage non enregistré")} variant="warn">
          {t(error)}
        </StatePanel>
      )}
    </div>
  );
}

/** Réglages de la cote trade Alt+D (PoE 2), repris d'Exiled Exchange 2. */
export function PriceCheckCard({ settings, onSettings }: { settings: Settings | null; onSettings: (s: Settings) => void }) {
  const actuel: PriceCheckSettings = settings?.priceCheck ?? COTE_PAR_DEFAUT;
  const [ligue, setLigue] = useState<string | null>(null);
  const [compte, setCompte] = useState<string | null>(null);
  const [marge, setMarge] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [info, setInfo] = useState<string | null>(null);
  const exacte = actuel.statMargin === 0;

  async function enregistrer(change: Partial<PriceCheckSettings>) {
    setError(null);
    setInfo(null);
    const suivant = { ...actuel, ...change };
    if (JSON.stringify(suivant) === JSON.stringify(actuel)) return;
    try {
      onSettings(await commands.setPriceCheck(suivant));
      setInfo(t("Réglage de la cote enregistré."));
    } catch (err) {
      setError(message(err));
    }
  }
  const texte = (v: string | null) => (v && v.trim() !== "" ? v.trim() : null);
  function enregistrerMarge(saisie: string) {
    const n = Number(saisie.trim());
    if (!Number.isInteger(n) || n < 1 || n > COTE_MARGE_MAX) {
      setError(t("Indique une marge entière de 1 à {max} %.", { max: COTE_MARGE_MAX }));
      return;
    }
    setMarge(null);
    void enregistrer({ statMargin: n });
  }

  return (
    <div className="space-y-4 text-sm">
      <div className="space-y-1">
        <p className="text-text-muted">{t("Ligue privée")}</p>
        <input
          type="text"
          value={ligue ?? actuel.privateLeague ?? ""}
          disabled={!settings}
          onChange={(e) => setLigue(e.target.value)}
          onBlur={() => ligue !== null && void enregistrer({ privateLeague: texte(ligue) }).then(() => setLigue(null))}
          placeholder="My League (PL12345)"
          aria-label={t("Ligue privée")}
          className={`${champ} w-72 disabled:opacity-50`}
        />
        <p className="text-xs text-text-subtle">
          {t("Laisse vide pour coter dans la ligue souhaitée. Sinon, son nom exact tel que sur le site de trade.")}
        </p>
      </div>
      <div className="space-y-1">
        <p className="text-text-muted">{t("Nom de compte")}</p>
        <input
          type="text"
          value={compte ?? actuel.accountName ?? ""}
          disabled={!settings}
          onChange={(e) => setCompte(e.target.value)}
          onBlur={() => compte !== null && void enregistrer({ accountName: texte(compte) }).then(() => setCompte(null))}
          placeholder="Nom#1234"
          aria-label={t("Nom de compte")}
          className={`${champ} w-72 disabled:opacity-50`}
        />
        <p className="text-xs text-text-subtle">{t("Tes propres annonces sont écartées du prix estimé.")}</p>
      </div>
      <div className="space-y-1">
        <p className="text-text-muted">{t("Valeur des mods cherchés")}</p>
        <div className="flex flex-wrap items-center gap-3">
          <label className={`flex items-center gap-1.5 ${exacte ? "opacity-50" : ""}`}>
            <span>−</span>
            <input
              type="number"
              min={1}
              max={COTE_MARGE_MAX}
              value={marge ?? (exacte ? String(COTE_PAR_DEFAUT.statMargin) : String(actuel.statMargin))}
              disabled={!settings || exacte}
              onChange={(e) => setMarge(e.target.value)}
              onBlur={() => marge !== null && enregistrerMarge(marge)}
              aria-label={t("Marge des mods cherchés, en pour cent")}
              className={`${champ} w-16 text-right disabled:opacity-50`}
            />
            <span>%</span>
          </label>
          <label className="flex items-center gap-1.5 text-text-muted">
            <input
              type="checkbox"
              checked={exacte}
              disabled={!settings}
              onChange={(e) => void enregistrer({ statMargin: e.target.checked ? 0 : COTE_PAR_DEFAUT.statMargin })}
              className="accent-[var(--color-accent)]"
            />
            {t("Valeur exacte")}
          </label>
        </div>
        <p className="text-xs text-text-subtle">
          {t("Ctrl+D cherche chaque mod à au moins cette part de sa valeur (−20 % par défaut). Ajustable ensuite mod par mod dans l'overlay.")}
        </p>
      </div>
      <div className="space-y-1">
        <p className="text-text-muted">{t("Devise des prix")}</p>
        <div role="radiogroup" aria-label={t("Devise des prix")} className="flex gap-2">
          {(["exalted", "chaos"] as const).map((d) => {
            const actif = actuel.currency === d;
            return (
              <button
                key={d}
                type="button"
                role="radio"
                aria-checked={actif}
                disabled={!settings}
                onClick={() => !actif && void enregistrer({ currency: d })}
                className={`rounded-chip border px-3 py-1.5 text-sm disabled:opacity-50 ${actif ? "border-accent bg-accent text-accent-ink" : "border-ink-600 text-text-primary hover:bg-ink-800"}`}
              >
                {d === "exalted" ? "Exalted Orb" : "Chaos Orb"}
              </button>
            );
          })}
        </div>
        <p className="text-xs text-text-subtle">{t("Au-delà d'une divine, le prix reste affiché en divines.")}</p>
      </div>
      <div className="space-y-1">
        <p className="text-text-muted">{t("Vendeurs")}</p>
        <div role="radiogroup" aria-label={t("Vendeurs")} className="flex flex-wrap gap-2">
          {VENDEURS.map((v) => {
            const actif = (actuel.sellers ?? "both") === v;
            return (
              <button
                key={v}
                type="button"
                role="radio"
                aria-checked={actif}
                disabled={!settings}
                onClick={() => !actif && void enregistrer({ sellers: v })}
                className={`rounded-chip border px-3 py-1.5 text-sm disabled:opacity-50 ${actif ? "border-accent bg-accent text-accent-ink" : "border-ink-600 text-text-primary hover:bg-ink-800"}`}
              >
                {VENDEURS_LIBELLES[v]}
              </button>
            );
          })}
        </div>
        <p className="text-xs text-text-subtle">
          {t("Comme le menu du site de trade. Changeable aussi dans l'overlay, à côté des mods cherchés.")}
        </p>
      </div>
      {info && <p className="text-xs text-signal-gain">{info}</p>}
      {error && (
        <StatePanel icon="alert" title={t("Réglage non enregistré")} variant="warn">
          {t(error)}
        </StatePanel>
      )}
    </div>
  );
}

/** Affichage du plan de la Forge (PoE 2 et PoE 1) ; aussi modifiable par les boutons au-dessus du plan. */
const VUES_ARBRE: { id: VueArbre; titre: string; aide: string }[] = [
  {
    id: "ligne",
    titre: nt("Ligne"),
    aide: nt("Le chemin recommandé en ligne droite, de la base à l'objectif ; sous chaque étape, quoi faire si ça rate."),
  },
  {
    id: "arbre",
    titre: nt("Arbre"),
    aide: nt("Toutes les situations de l'objet en cases reliées : une seule case pour les abandons, le chemin recommandé en vert, des flèches plus épaisses quand la chance est grande."),
  },
  {
    id: "organigramme",
    titre: nt("Organigramme"),
    aide: nt("Le chemin recommandé en « si / alors » : une monnaie, puis une question sur l'objet. Oui continue à droite, Non dit quoi faire juste en dessous."),
  },
  {
    id: "tableau",
    titre: nt("Tableau"),
    aide: nt("Une ligne par situation de l'objet : la monnaie à utiliser, la chance d'avancer et le coût restant. La ligne de ton objet est en haut."),
  },
];

export function ForgeArbreCard() {
  const [vue, setVue] = useVueArbre();
  return (
    <div className="space-y-3 text-sm">
      <div role="radiogroup" aria-label={t("Affichage du plan de la Forge")} className="flex gap-2">
        {VUES_ARBRE.map((v) => {
          const actif = vue === v.id;
          return (
            <button
              key={v.id}
              type="button"
              role="radio"
              aria-checked={actif}
              onClick={() => setVue(v.id)}
              className={`rounded-chip border px-3 py-1.5 text-sm ${actif ? "border-accent bg-accent text-accent-ink" : "border-ink-600 text-text-primary hover:bg-ink-800"}`}
            >
              {t(v.titre)}
            </button>
          );
        })}
      </div>
      <p className="text-xs text-text-subtle">{t(VUES_ARBRE.find((v) => v.id === vue)!.aide)}</p>
    </div>
  );
}
