import "@augur/ui/styles.css";
import "./main.css";
import {
  Icon,
  ItemTooltip,
  Kbd,
  StatePanel,
  UpdateButton,
  UpdateStatus,
  locale,
  nt,
  t,
  useLangue,
  type OverlayState,
  type ParsedItem,
} from "@augur/ui";
import { StrictMode, useEffect, useState, type ReactNode } from "react";
import { createRoot } from "react-dom/client";
import { commands, isAppError, isTauri, on, suivreLangue, type ClientLogStatus, type Game, type Settings } from "../bridge";
import { JEUX, jeuActif } from "./game";
import { Bienvenue } from "./Bienvenue";
import { CharacterCard } from "./CharacterCard";
import { CraftProposalFree } from "./CraftProposal";
import { GearBudget } from "./GearBudget";
import { GapCard } from "./GapCard";
import { ClientLogCard } from "./ClientLogCard";
import { BugReportCard, DiagnosticCard, IdeaCard } from "./DiagnosticCards";
import { AutoStartCard, ChatCommandsCard, ForgeArbreCard, LangueCard, LeagueCard, OverlayCard, PriceCheckCard, ShortcutsCard, UpgradeBudgetCard } from "./SettingsCards";
import { afficherRaccourci, SHORTCUTS_PAR_DEFAUT } from "./shortcuts";
import { summarizeClientLog } from "./clientLog";
import { ForgeCard, type ForgeExternalRequest } from "./ForgeCard";
import { ReforgeCard } from "./ReforgeCard";
import { ForgePoe1Card } from "./ForgePoe1Card";
import { LedgerCard } from "./LedgerCard";
import { XpCard } from "./XpCard";
import { MeasureCard } from "./MeasureCard";
import { AffichageContext, DEVISES, useAffichage } from "./devise";
import { AffichagePoe1Context, DEVISES_POE1, useAffichagePoe1 } from "./devisePoe1";
import { useUpdates } from "./useUpdates";
import { EVENEMENT_OUVRIR_PAGE, NotificationsProvider } from "./retours";
import { Palette, type CommandePalette } from "./Palette";

/** Pas de canal bêta tant que les mises à jour passent par GitHub Releases (voir src-tauri/src/updates.rs). */
const BETA_AVAILABLE = false;

function Card({ title, id, children }: { title: string; id?: string; children: ReactNode }) {
  return (
    <section id={id} className="scroll-mt-6 rounded-panel border border-ink-700 bg-ink-900 p-4">
      <h2 className="mb-3 text-xs font-semibold uppercase tracking-wider text-text-subtle">{title}</h2>
      {children}
    </section>
  );
}

function Status({ ok, label }: { ok: boolean; label: string }) {
  return (
    <p className="flex items-center gap-2 text-sm">
      <span className={ok ? "text-signal-gain" : "text-text-subtle"}>
        <Icon name={ok ? "check" : "flat"} size={14} />
      </span>
      {label}
    </p>
  );
}

/** Sélecteur « POE 1 / POE 2 », en haut de la barre latérale. */
function GameSwitch({ game, disabled, onChoose }: { game: Game; disabled: boolean; onChoose: (g: Game) => void }) {
  return (
    <div className="flex overflow-hidden rounded-chip border border-ink-600 text-xs" role="radiogroup" aria-label={t("Jeu")}>
      {JEUX.map((j) => {
        const actif = game === j.id;
        return (
          <button
            key={j.id}
            type="button"
            role="radio"
            aria-checked={actif}
            disabled={disabled}
            onClick={() => !actif && onChoose(j.id)}
            className={`flex-1 px-1 py-1.5 font-semibold disabled:opacity-50 ${actif ? "bg-accent text-accent-ink" : "text-text-muted hover:bg-ink-800"}`}
          >
            {j.nom}
          </button>
        );
      })}
    </div>
  );
}

type PageId = "copilot" | "forge" | "ledger" | "outils" | "reglages";

/** Barre latérale (reprise de l'ancienne appli de craft de Max) : modules, puis outils et réglages. */
const PAGES: { id: PageId; nom: string; desc: string; groupe: 0 | 1 }[] = [
  {
    id: "copilot",
    nom: "Copilot",
    desc: nt("Ton personnage, ta cible et ce qui les sépare, les raccourcis en jeu et le dernier objet analysé."),
    groupe: 0,
  },
  {
    id: "forge",
    nom: "Forge",
    desc: nt("Décris l'objet voulu : le solveur cherche la suite de monnaies au coût moyen minimal, avec ses embranchements."),
    groupe: 0,
  },
  { id: "ledger", nom: "Atlas Ledger", desc: nt("Suivi de tes sessions de farm de cartes et historique."), groupe: 0 },
  { id: "outils", nom: nt("Outils"), desc: nt("Session de mesures et banc d'essai du parseur."), groupe: 1 },
  {
    id: "reglages",
    nom: nt("Réglages"),
    desc: nt("Langue, journal du jeu, ligue souhaitée, raccourcis, mises à jour, diagnostic et signalement de bug."),
    groupe: 1,
  },
];

const CLE_PAGE = "augur.page";

type OngletCopilot = "perso" | "craft" | "jeu";

/** Onglets de la page Copilot (idée n°2 du 29/12) : les cartes rangées en trois sections. */
const ONGLETS_COPILOT: { id: OngletCopilot; nom: string }[] = [
  { id: "perso", nom: nt("Personnage et cible") },
  { id: "craft", nom: nt("Craft et budget") },
  { id: "jeu", nom: nt("En jeu : raccourcis et dernier objet") },
];

const CLE_ONGLET_COPILOT = "augur.copilot.onglet";

function ongletCopilotInitial(): OngletCopilot {
  try {
    const o = localStorage.getItem(CLE_ONGLET_COPILOT);
    if (ONGLETS_COPILOT.some((x) => x.id === o)) return o as OngletCopilot;
  } catch {
    // Stockage indisponible : premier onglet.
  }
  return "perso";
}

/** Groupes de la page Réglages (sommaire collant en haut de la page). */
const GROUPES_REGLAGES = [
  { id: "reglages-general", nom: nt("Général") },
  { id: "reglages-overlay", nom: nt("Overlay et raccourcis") },
  { id: "reglages-cotes", nom: nt("Cotes et recherches") },
  { id: "reglages-aide", nom: nt("Mises à jour et aide") },
];

function pageInitiale(): PageId {
  try {
    const p = localStorage.getItem(CLE_PAGE);
    if (PAGES.some((x) => x.id === p)) return p as PageId;
  } catch {
    // Stockage indisponible : page par défaut.
  }
  return "copilot";
}

/** Fenêtre principale : barre latérale à gauche, une page par module. */
function App() {
  // Toute la fenêtre se redessine quand la langue change.
  useLangue();
  const [state, setState] = useState<OverlayState | null>(null);
  const [clientLog, setClientLog] = useState<ClientLogStatus | null>(null);
  const [text, setText] = useState("");
  const [parsed, setParsed] = useState<ParsedItem | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [dernier, setDernier] = useState<{ item: ParsedItem; a: Date } | null>(null);
  const [page, setPage] = useState<PageId>(pageInitiale);
  const [erreurJeu, setErreurJeu] = useState<string | null>(null);
  const [forgeDemande, setForgeDemande] = useState<ForgeExternalRequest | null>(null);
  const [ongletCopilot, setOngletCopilot] = useState<OngletCopilot>(ongletCopilotInitial);
  // Un objet copié en jeu pas encore vu dans l'onglet « En jeu ».
  const [objetNonVu, setObjetNonVu] = useState(false);
  const [paletteOuverte, setPaletteOuverte] = useState(false);
  const updates = useUpdates();
  const affichage = useAffichage();
  const affichagePoe1 = useAffichagePoe1();
  const game = jeuActif(settings);
  const poe1 = game === "poe1";
  // Version des données embarquées du jeu choisi.
  const versionDonnees = poe1 ? state?.dataPatchPoe1 : state?.dataPatch;

  async function choisirJeu(g: Game) {
    setErreurJeu(null);
    try {
      setSettings(await commands.setGame(g));
    } catch (err) {
      setErreurJeu(isAppError(err) ? err.message : String(err));
    }
  }

  function ouvrir(p: PageId) {
    setPage(p);
    try {
      localStorage.setItem(CLE_PAGE, p);
    } catch {
      // Stockage indisponible : la page n'est pas retenue.
    }
  }

  function choisirOngletCopilot(o: OngletCopilot) {
    setOngletCopilot(o);
    if (o === "jeu") setObjetNonVu(false);
    try {
      localStorage.setItem(CLE_ONGLET_COPILOT, o);
    } catch {
      // Stockage indisponible : l'onglet n'est pas retenu.
    }
  }

  function allerA(carte: string) {
    ouvrir("reglages");
    // Après l'affichage de la page Réglages.
    setTimeout(() => document.getElementById(carte)?.scrollIntoView({ behavior: "smooth" }), 0);
  }

  // Lien d'une carte vers une autre page (« Ouvrir la Forge » après « Suivre dans la Forge »).
  useEffect(() => {
    const aller = (e: Event) => {
      const p = PAGES.find((x) => x.id === (e as CustomEvent<string>).detail);
      if (p) ouvrir(p.id);
    };
    window.addEventListener(EVENEMENT_OUVRIR_PAGE, aller);
    return () => window.removeEventListener(EVENEMENT_OUVRIR_PAGE, aller);
  }, []);

  // Ctrl+1 à Ctrl+5 : changer de page ; Ctrl+K : palette de commandes.
  useEffect(() => {
    const touche = (e: KeyboardEvent) => {
      if (!e.ctrlKey || e.altKey || e.shiftKey) return;
      if (e.key.toLowerCase() === "k") {
        e.preventDefault();
        setPaletteOuverte((o) => !o);
        return;
      }
      const p = PAGES[Number(e.key) - 1];
      if (p) {
        e.preventDefault();
        ouvrir(p.id);
      }
    };
    window.addEventListener("keydown", touche);
    return () => window.removeEventListener("keydown", touche);
  }, []);

  useEffect(() => {
    if (isTauri()) void commands.getSettings().then(setSettings).catch(() => undefined);
  }, []);

  async function toggleBeta(beta: boolean) {
    try {
      setSettings(await commands.setUpdateChannel(beta));
      void updates.check();
    } catch (err) {
      setError(isAppError(err) ? err.message : String(err));
    }
  }

  useEffect(() => {
    if (!isTauri()) return;
    // Fenêtre cachée ou réduite : pas de relevé (rien à afficher), reprise dès son retour.
    const refresh = () => {
      if (document.hidden) return;
      void commands.getOverlayState().then(setState).catch(() => undefined);
    };
    refresh();
    const timer = setInterval(refresh, 2_000);
    document.addEventListener("visibilitychange", refresh);
    void commands.getClientLogStatus().then(setClientLog).catch(() => undefined);
    const unlisten = on.clientLogStatus(setClientLog);
    const unlistenItem = on.itemCopied((item) => {
      setDernier({ item, a: new Date() });
      setObjetNonVu(true);
    });
    return () => {
      clearInterval(timer);
      document.removeEventListener("visibilitychange", refresh);
      void unlisten.then((f) => f());
      void unlistenItem.then((f) => f());
    };
  }, []);

  const logSummary = summarizeClientLog(clientLog);
  const raccourcis = settings?.shortcuts ?? SHORTCUTS_PAR_DEFAUT;

  async function tryParse() {
    setError(null);
    setParsed(null);
    if (!isTauri()) {
      setError(t("Le banc d'essai du parseur fonctionne dans l'application."));
      return;
    }
    try {
      setParsed(await commands.parseClipboardItem(text));
    } catch (err) {
      setError(isAppError(err) ? err.message : String(err));
    }
  }

  const groupePage = t("Page");
  const groupeReglage = t("Réglage");
  const groupeAction = t("Action");
  const commandesPalette: CommandePalette[] = [
    ...PAGES.map((p, i) => ({ id: `page-${p.id}`, nom: t(p.nom), groupe: `${groupePage} · Ctrl+${i + 1}`, mots: p.desc, lancer: () => ouvrir(p.id) })),
    ...ONGLETS_COPILOT.map((o) => ({
      id: `copilot-${o.id}`,
      nom: `Copilot : ${t(o.nom)}`,
      groupe: groupePage,
      lancer: () => {
        ouvrir("copilot");
        choisirOngletCopilot(o.id);
      },
    })),
    ...(
      [
        ["reglage-langue", nt("Langue de l'interface"), "language english français"],
        ["reglage-demarrage", nt("Démarrage automatique"), "windows autostart"],
        ["reglage-journal", nt("Journal du jeu (Client.txt)"), "log zone"],
        ["reglage-ligue", nt("Ligue souhaitée"), "league"],
        ["reglage-arbre", nt("Plan de la Forge"), "arbre ligne graphe craft"],
        ["reglage-overlay", nt("Affichage de l'overlay"), "taille compact épingler"],
        ["reglage-raccourcis", nt("Raccourcis de l'overlay"), "touches shortcuts"],
        ["reglage-chat", nt("Commandes de chat"), "hideout refuge"],
        ["reglage-cote", nt("Cote trade (Ctrl+D)"), "prix price"],
        ["reglage-upgrades", nt("Recherche d'upgrades (Alt+U)"), "budget"],
        ["reglage-maj", nt("Mises à jour"), "update version"],
        ["reglage-diagnostic", nt("Diagnostic"), "journal log performances"],
      ] as const
    ).map(([id, nom, mots]) => ({ id, nom: t(nom), groupe: groupeReglage, mots, lancer: () => allerA(id) })),
    {
      id: "action-importer",
      nom: t("Importer mon personnage (code Path of Building)"),
      groupe: groupeAction,
      mots: "pob build",
      lancer: () => {
        ouvrir("copilot");
        choisirOngletCopilot("perso");
        setTimeout(() => document.getElementById("carte-personnage")?.scrollIntoView({ behavior: "smooth" }), 0);
      },
    },
    {
      id: "action-jeu",
      nom: poe1 ? t("Passer à PoE 2") : t("Passer à PoE 1"),
      groupe: groupeAction,
      mots: "jeu game poe1 poe2",
      lancer: () => void choisirJeu(poe1 ? "poe2" : "poe1"),
    },
    { id: "action-maj", nom: t("Rechercher des mises à jour"), groupe: groupeAction, lancer: () => void updates.check() },
    { id: "action-bug", nom: t("Signaler un bug"), groupe: groupeAction, lancer: () => allerA("signaler-bug") },
    { id: "action-idee", nom: t("Proposer une idée"), groupe: groupeAction, lancer: () => allerA("proposer-idee") },
  ];

  const courante = PAGES.find((p) => p.id === page)!;
  const lien = (p: (typeof PAGES)[number], i: number) => (
    <button
      key={p.id}
      type="button"
      onClick={() => ouvrir(p.id)}
      aria-current={page === p.id ? "page" : undefined}
      title={`Ctrl+${i + 1}`}
      className={`block w-full border-l-[3px] px-4 py-2 text-left text-sm ${
        page === p.id
          ? "border-accent bg-ink-850 font-semibold text-accent"
          : "border-transparent text-text-muted hover:bg-ink-850 hover:text-text-primary"
      }`}
    >
      <span className="flex items-center justify-between gap-2">
        {t(p.nom)}
        <span className="font-mono text-[10px] font-normal text-text-subtle" aria-hidden>
          Ctrl+{i + 1}
        </span>
      </span>
    </button>
  );

  return (
    <AffichageContext.Provider value={affichage}>
      <AffichagePoe1Context.Provider value={affichagePoe1}>
      <NotificationsProvider>
      <Palette ouverte={paletteOuverte} commandes={commandesPalette} onFermer={() => setPaletteOuverte(false)} />
      <div className="flex min-h-screen">
        <aside className="sticky top-0 flex h-screen w-52 shrink-0 flex-col border-r border-ink-700 bg-ink-900 py-5">
          <div className="mb-4 px-4">
            <p className="font-display text-xl font-semibold text-accent">Augur</p>
            <p className="text-xs text-text-subtle">{state ? `v${state.appVersion}` : "Upgrade Copilot"}</p>
            <div className="mt-3">
              <GameSwitch game={game} disabled={!settings} onChoose={(g) => void choisirJeu(g)} />
              {erreurJeu && <p className="mt-1.5 text-[11px] text-signal-warn">{erreurJeu}</p>}
            </div>
          </div>
          <div className="mb-3 px-4">
            <button
              type="button"
              onClick={() => setPaletteOuverte(true)}
              className="flex w-full items-center justify-between rounded-chip border border-ink-600 px-2 py-1 text-xs text-text-subtle hover:bg-ink-800 hover:text-text-primary"
            >
              {t("Rechercher…")}
              <span className="font-mono text-[10px]">Ctrl+K</span>
            </button>
          </div>
          <nav aria-label={t("Modules")}>
            {PAGES.filter((p) => p.groupe === 0).map((p) => lien(p, PAGES.indexOf(p)))}
            <div className="mx-4 my-2 border-t border-ink-700" />
            {PAGES.filter((p) => p.groupe === 1).map((p) => lien(p, PAGES.indexOf(p)))}
          </nav>

          <div className="mt-5 px-4" hidden={poe1}>
            <p className="mb-1.5 text-xs text-text-subtle">{t("Coûts affichés en")}</p>
            <div className="flex overflow-hidden rounded-chip border border-ink-600 text-xs" role="radiogroup" aria-label={t("Monnaie des coûts")}>
              {DEVISES.map((d) => {
                const actif = affichage.affichage.devise === d.id;
                const sansTaux = affichage.affichage.taux[d.id] <= 0;
                return (
                  <button
                    key={d.id}
                    type="button"
                    role="radio"
                    aria-checked={actif}
                    disabled={sansTaux}
                    title={sansTaux ? t("Ouvre la Forge pour charger les prix") : undefined}
                    onClick={() => affichage.choisir(d.id)}
                    className={`flex-1 px-1 py-1 disabled:opacity-40 ${actif ? "bg-accent font-semibold text-accent-ink" : "text-text-muted hover:bg-ink-800"}`}
                  >
                    {d.nom}
                  </button>
                );
              })}
            </div>
          </div>

          <div className="mt-5 px-4" hidden={!poe1}>
            <p className="mb-1.5 text-xs text-text-subtle">{t("Coûts affichés en")}</p>
            <div className="flex overflow-hidden rounded-chip border border-ink-600 text-xs" role="radiogroup" aria-label={t("Monnaie des coûts")}>
              {DEVISES_POE1.map((d) => {
                const actif = affichagePoe1.affichage.devise === d.id;
                const sansTaux = d.id === "divine" && affichagePoe1.affichage.divine <= 0;
                return (
                  <button
                    key={d.id}
                    type="button"
                    role="radio"
                    aria-checked={actif}
                    disabled={sansTaux}
                    title={sansTaux ? t("Ouvre la Forge pour charger les prix") : undefined}
                    onClick={() => affichagePoe1.choisir(d.id)}
                    className={`flex-1 px-1 py-1 disabled:opacity-40 ${actif ? "bg-accent font-semibold text-accent-ink" : "text-text-muted hover:bg-ink-800"}`}
                  >
                    {d.nom}
                  </button>
                );
              })}
            </div>
          </div>

          <div className="mt-auto space-y-1.5 px-4">
            <Status ok={Boolean(state?.gameFocused)} label={state?.gameFocused ? t("Jeu au premier plan") : t("Jeu non détecté")} />
            <Status ok={logSummary.ok} label={t(logSummary.label)} />
            <Status ok={Boolean(versionDonnees)} label={versionDonnees ? t("Données du jeu : {version}", { version: versionDonnees }) : t("Données du jeu indisponibles")} />
            <div className="space-y-1.5 pt-2">
              <UpdateStatus update={updates.update} />
              <UpdateButton
                update={updates.update}
                onCheck={() => void updates.check()}
                onInstall={() => void updates.install()}
                className="w-full whitespace-nowrap px-1 py-1 text-[11px]"
              />
            </div>
            <button
              type="button"
              onClick={() => allerA("signaler-bug")}
              className="w-full whitespace-nowrap rounded-chip border border-ink-600 px-1 py-1 text-[11px] text-text-primary hover:bg-ink-800"
            >
              {t("Signaler un bug")}
            </button>
            <button
              type="button"
              onClick={() => allerA("proposer-idee")}
              className="w-full whitespace-nowrap rounded-chip border border-ink-600 px-1 py-1 text-[11px] text-text-primary hover:bg-ink-800"
            >
              {t("Proposer une idée")}
            </button>
            {/* Mention demandée par GGG aux outils tiers (pathofexile.com/developer/docs). */}
            <p className="pt-1 text-[10px] leading-snug text-text-subtle">
              {t("Augur n'est ni affilié à Grinding Gear Games ni approuvé par eux.")}
            </p>
          </div>
        </aside>

        <main className="min-w-0 flex-1 space-y-5 px-8 py-6">
          <header>
            <h1 className="font-display text-2xl font-semibold text-text-primary">{t(courante.nom)}</h1>
            <p className="mt-1 text-sm text-text-subtle">
              {page === "forge" && poe1
                ? t("Décris l'objet voulu : Forge compare les méthodes de spam (Alteration, Chaos, Alchemy, Essences, Fossiles) par coût moyen.")
                : t(courante.desc)}
            </p>
          </header>

          {/* Les pages restent montées : changer de page ne perd ni un plan Forge ni une session Ledger. */}

          <div hidden={page !== "copilot"} className="augur-page space-y-4">
            <Bienvenue
              game={game}
              clientLog={clientLog}
              settings={settings}
              onEtape={(e) => {
                if (e === "journal") return allerA("reglage-journal");
                if (e === "ligue") return allerA("reglage-ligue");
                choisirOngletCopilot("perso");
                setTimeout(() => document.getElementById("carte-personnage")?.scrollIntoView({ behavior: "smooth" }), 0);
              }}
            />
            <div className="flex gap-1 text-sm" role="tablist" aria-label={t("Sections de Copilot")}>
              {ONGLETS_COPILOT.map((o) => (
                <button
                  key={o.id}
                  type="button"
                  role="tab"
                  aria-selected={ongletCopilot === o.id}
                  onClick={() => choisirOngletCopilot(o.id)}
                  className={`relative rounded-chip px-3 py-1 ${ongletCopilot === o.id ? "bg-ink-800 text-text-primary" : "text-text-subtle hover:text-text-primary"}`}
                >
                  {t(o.nom)}
                  {o.id === "jeu" && objetNonVu && (
                    <span className="absolute -right-0.5 -top-0.5 size-2 rounded-full bg-accent motion-safe:animate-pulse" aria-label={t("Nouvel objet analysé")} />
                  )}
                </button>
              ))}
            </div>
            {/* Les onglets restent montés : changer d'onglet ne relance aucun calcul. */}
            <div hidden={ongletCopilot !== "perso"} className="augur-page space-y-4">
              <div className="grid grid-cols-2 gap-4">
                <Card title={t("Personnage {jeu} : où j'en suis", { jeu: poe1 ? "PoE 1" : "PoE 2" })} id="carte-personnage">
                  <CharacterCard key={game} game={game} />
                </Card>
                <Card title={t("Cible {jeu} : où je vais", { jeu: poe1 ? "PoE 1" : "PoE 2" })}>
                  <CharacterCard key={`${game}-cible`} game={game} target />
                </Card>
              </div>
              <Card title={t("Écart actuel → cible")}>
                <GapCard key={game} game={game} />
              </Card>
            </div>
            <div hidden={ongletCopilot !== "craft"} className="augur-page space-y-4">
              <Card title={t("Craft proposé selon budget, sans cible")}>
                {poe1 ? (
                  <p className="text-sm text-text-subtle">
                    {t("Pas encore en PoE 1 : importe une cible pour un craft proposé par emplacement (onglet Personnage et cible), ou répartis ton budget ci-dessous.")}
                  </p>
                ) : (
                  <CraftProposalFree key={game} />
                )}
              </Card>
              <Card title={t("Répartir un budget sur l'équipement")}>
                <GearBudget key={game} game={game} />
              </Card>
              <Card title={t("Quel mod reforger ?")}>
                <ReforgeCard
                  key={game}
                  game={game}
                  onForge={(demande) => {
                    setForgeDemande({ demande });
                    ouvrir("forge");
                  }}
                />
              </Card>
            </div>
            <div hidden={ongletCopilot !== "jeu"} className="augur-page space-y-4">
              <div className="grid grid-cols-2 gap-4">
                <Card title={t("Raccourcis")}>
                  <ul className="space-y-2 text-sm text-text-muted">
                    <li>
                      <Kbd>Ctrl+C</Kbd> {poe1 ? t("sur un objet en jeu : ouvre l'overlay avec sa cote poe.ninja") : t("sur un objet en jeu : ouvre l'overlay")}
                    </li>
                    <li>
                      <Kbd>Ctrl+Alt+C</Kbd> {t("sur l'objet en cours de craft : prochaine étape du plan Forge")}
                    </li>
                    <li>
                      <Kbd>{afficherRaccourci(raccourcis.closeOverlay)}</Kbd> {t("ferme l'overlay (actif seulement quand il est affiché)")}
                    </li>
                    <li>
                      <Kbd>{afficherRaccourci(raccourcis.upgradeSearch)}</Kbd> {t("cherche un meilleur objet pour cet emplacement (ouvre le site de trade)")}
                    </li>
                    <li className={poe1 ? "opacity-60" : undefined}>
                      <Kbd>{afficherRaccourci(raccourcis.priceCheck)}</Kbd> {t("sur un objet en jeu : sa cote seule, sans comparaison")}
                      {poe1 && ` ${t("(PoE 2 seulement)")}`}
                    </li>
                    <li>
                      <Kbd>{afficherRaccourci(raccourcis.calculator)}</Kbd> {t("ouvre la calculatrice en jeu")}
                    </li>
                    <li>
                      <Kbd>Ctrl+1</Kbd>…<Kbd>Ctrl+5</Kbd> {t("dans cette fenêtre : change de page")}
                    </li>
                    <li>
                      <Kbd>Ctrl+K</Kbd> {t("dans cette fenêtre : cherche une page, un réglage ou une action")}
                    </li>
                  </ul>
                  <button type="button" onClick={() => ouvrir("reglages")} className="mt-2 text-xs text-accent hover:underline">
                    {t("Modifier les raccourcis")}
                  </button>
                  <p className="mt-3 text-xs text-text-subtle">
                    {t("Le jeu doit être en mode « fenêtré sans bordure » pour que l'overlay s'affiche par-dessus.")}
                  </p>
                </Card>
                <Card title={t("Dernier objet analysé")}>
                  {dernier ? (
                    <div className="space-y-2">
                      <p className="text-xs text-text-subtle">
                        {t("Copié en jeu à {heure}", { heure: dernier.a.toLocaleTimeString(locale(), { hour: "2-digit", minute: "2-digit" }) })}
                      </p>
                      <ItemTooltip item={dernier.item} />
                    </div>
                  ) : (
                    <p className="text-sm text-text-subtle">
                      {t("Aucun objet depuis l'ouverture d'Augur : fais")} <Kbd>Ctrl+C</Kbd> {t("sur un objet en jeu, il s'affichera ici.")}
                    </p>
                  )}
                </Card>
              </div>
            </div>
          </div>

          <div hidden={page !== "forge" || poe1} className="augur-page">
            <ForgeCard ligue={settings?.league ?? null} onReglages={() => ouvrir("reglages")} demandeExterne={forgeDemande} />
          </div>

          <div hidden={page !== "forge" || !poe1} className="augur-page">
            <ForgePoe1Card />
          </div>

          <div hidden={page !== "ledger"} className="augur-page space-y-4">
            <Card title={t("Suivi d'XP")}>
              <XpCard />
            </Card>
            {/* Un historique par jeu : changer de jeu recharge la carte. */}
            <LedgerCard key={game} />
          </div>

          <div hidden={page !== "outils"} className="augur-page space-y-4">
            {/* Une session note le jeu actif à son début (PoE 1 ou PoE 2). */}
            <Card title={t("Session de mesures")}>
              <MeasureCard />
            </Card>
            <Card title={t("Banc d'essai du parseur")}>
              <div className="grid grid-cols-2 gap-4">
                <div className="space-y-2">
                  <textarea
                    value={text}
                    onChange={(e) => setText(e.target.value)}
                    placeholder={t("Colle ici le texte d'un objet copié en jeu (Ctrl+C).")}
                    className="h-64 w-full resize-none rounded-chip border border-ink-700 bg-ink-950 p-2 font-mono text-xs text-text-primary placeholder:text-text-subtle"
                  />
                  <button
                    type="button"
                    onClick={() => void tryParse()}
                    className="rounded-chip bg-accent px-3 py-1.5 text-sm font-semibold text-accent-ink hover:bg-accent-strong"
                  >
                    {t("Analyser")}
                  </button>
                </div>
                <div>
                  {parsed && <ItemTooltip item={parsed} />}
                  {error && (
                    <StatePanel icon="alert" title={t("Objet non reconnu")} variant="warn">
                      {t(error)}
                    </StatePanel>
                  )}
                </div>
              </div>
            </Card>
          </div>

          <div hidden={page !== "reglages"} className="augur-page space-y-4">
            {/* Sommaire collant : 14 cartes, rangées en quatre groupes. */}
            <nav
              aria-label={t("Sommaire des réglages")}
              className="sticky top-0 z-10 -mx-1 flex flex-wrap gap-1 rounded-panel border border-ink-700 bg-ink-950/95 px-2 py-1.5 text-xs backdrop-blur"
            >
              {GROUPES_REGLAGES.map((g) => (
                <button
                  key={g.id}
                  type="button"
                  onClick={() => document.getElementById(g.id)?.scrollIntoView({ behavior: "smooth" })}
                  className="rounded-chip px-2.5 py-1 text-text-muted hover:bg-ink-800 hover:text-text-primary"
                >
                  {t(g.nom)}
                </button>
              ))}
            </nav>
            <h2 id="reglages-general" className="scroll-mt-14 pt-2 font-display text-lg font-semibold text-text-primary">{t("Général")}</h2>
            <Card title={t("Langue de l'interface")} id="reglage-langue">
              <LangueCard settings={settings} onSettings={setSettings} />
            </Card>
            <Card title={t("Démarrage automatique")} id="reglage-demarrage">
              <AutoStartCard settings={settings} onSettings={setSettings} />
            </Card>
            <Card title={t("Journal du jeu (Client.txt)")} id="reglage-journal">
              <ClientLogCard key={game} status={clientLog} settings={settings} onSettings={setSettings} />
            </Card>
            <Card title={t("Ligue souhaitée")} id="reglage-ligue">
              <LeagueCard settings={settings} onSettings={setSettings} />
            </Card>
            <Card title={t("Plan de la Forge")} id="reglage-arbre">
              <ForgeArbreCard />
            </Card>
            <h2 id="reglages-overlay" className="scroll-mt-14 pt-2 font-display text-lg font-semibold text-text-primary">{t("Overlay et raccourcis")}</h2>
            <Card title={t("Affichage de l'overlay")} id="reglage-overlay">
              <OverlayCard settings={settings} onSettings={setSettings} />
            </Card>
            <Card title={t("Raccourcis de l'overlay")} id="reglage-raccourcis">
              <ShortcutsCard settings={settings} onSettings={setSettings} />
            </Card>
            <Card title={t("Commandes de chat")} id="reglage-chat">
              <ChatCommandsCard settings={settings} onSettings={setSettings} />
            </Card>
            <h2 id="reglages-cotes" className="scroll-mt-14 pt-2 font-display text-lg font-semibold text-text-primary">{t("Cotes et recherches")}</h2>
            <Card title={t("Cote trade (Ctrl+D)")} id="reglage-cote">
              {poe1 ? (
                <p className="text-sm text-text-subtle">
                  {t("PoE 2 seulement. En PoE 1, Ctrl+C sur un objet donne déjà sa cote poe.ninja dans l'overlay.")}
                </p>
              ) : (
                <PriceCheckCard settings={settings} onSettings={setSettings} />
              )}
            </Card>
            <Card title={t("Recherche d'upgrades (Alt+U)")} id="reglage-upgrades">
              <UpgradeBudgetCard key={game} settings={settings} onSettings={setSettings} />
            </Card>
            <h2 id="reglages-aide" className="scroll-mt-14 pt-2 font-display text-lg font-semibold text-text-primary">{t("Mises à jour et aide")}</h2>
            <Card title={t("Mises à jour")} id="reglage-maj">
              <div className="flex flex-wrap items-center gap-4 text-sm">
                <UpdateButton
                  update={updates.update}
                  onCheck={() => void updates.check()}
                  onInstall={() => void updates.install()}
                  idleLabel="Rechercher des mises à jour"
                  className="px-3 py-1.5"
                />
                <span className="text-text-subtle">
                  {updates.update.phase === "idle" && t("Vérification automatique au démarrage puis toutes les 6 heures.")}
                </span>
                {BETA_AVAILABLE && (
                  <label className="ml-auto flex items-center gap-2 text-text-muted">
                    <input
                      type="checkbox"
                      checked={settings?.betaChannel ?? false}
                      disabled={!settings}
                      onChange={(e) => void toggleBeta(e.target.checked)}
                      className="accent-[var(--color-accent)]"
                    />
                    {t("Rejoindre la bêta")}
                  </label>
                )}
              </div>
              <p className="mt-2 text-xs text-text-subtle">
                {t("Les mises à jour sont signées et vérifiées avant installation. Rien ne s'installe sans ton accord.")}
              </p>
            </Card>
            <Card title={t("Diagnostic")} id="reglage-diagnostic">
              <DiagnosticCard actif={page === "reglages"} />
            </Card>
            <Card title={t("Signaler un bug")} id="signaler-bug">
              <BugReportCard actif={page === "reglages"} />
            </Card>
            <Card title={t("Proposer une idée")} id="proposer-idee">
              <IdeaCard />
            </Card>
          </div>
        </main>
      </div>
      </NotificationsProvider>
      </AffichagePoe1Context.Provider>
    </AffichageContext.Provider>
  );
}

suivreLangue();

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
