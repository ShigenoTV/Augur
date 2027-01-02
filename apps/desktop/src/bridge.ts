/**
 * Pont typé vers le cœur Rust : commandes et événements du contrat.
 * Hors Tauri (navigateur, tests), `isTauri()` est faux et l'interface
 * bascule sur les données fictives de @augur/ui.
 */
import type {
  Langue,
  AppError,
  CharacterSummary,
  ItemDelta,
  OverlayState,
  ParsedItem,
  PriceEstimate,
  UpdateInfo,
  UpdateProgress,
  ZoneChanged,
} from "@augur/ui";
import { setLangue } from "@augur/ui";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export const EVENTS = {
  itemCopied: "augur://item-copied",
  /** Texte copié qui ressemble à un objet mais que le parseur refuse (charge : AppError). */
  itemUnrecognized: "augur://item-unrecognized",
  zoneChanged: "augur://zone-changed",
  overlayHidden: "augur://overlay-hidden",
  upgradeSearchRequested: "augur://upgrade-search-requested",
  /** Raccourci de la cote trade (Alt+D par défaut) pendant l'affichage de l'overlay. */
  priceCheckRequested: "augur://price-check-requested",
  /** Objet copié par le raccourci de cote (Alt+D sans Ctrl+C) : cote seule, sans Copilot. */
  itemPriceCheck: "augur://item-price-check",
  rateLimitChanged: "augur://rate-limit-changed",
  featureFlagsChanged: "augur://feature-flags-changed",
  updateAvailable: "augur://update-available",
  updateProgress: "augur://update-progress",
  updateCheckRequested: "augur://update-check-requested",
  clientLogStatus: "augur://client-log-status",
  measureSession: "augur://measure-session",
  ledgerSession: "augur://ledger-session",
  characterChanged: "augur://character-changed",
  /** Personnage cible importé ou oublié (charge : CharacterInfo | null). */
  targetChanged: "augur://target-changed",
  /** Affichage de l'overlay changé (charge : OverlaySettings). */
  overlaySettings: "augur://overlay-settings",
  /** Langue de l'interface changée (charge : Langue). */
  languageChanged: "augur://language-changed",
  /** Suivi d'XP changé (charge : XpStatus). */
  xpChanged: "augur://xp-changed",
  /** Calculatrice affichée ou masquée (charge : boolean). */
  calculatorVisible: "augur://calculator-visible",
  /** Saisie au clavier de la calculatrice active ou rendue au jeu (charge : boolean). */
  calculatorKeyboard: "augur://calculator-keyboard",
  /** Plan suivi ou historique de la Forge changé, ici ou depuis Copilot (charge : le jeu). */
  forgeTrackingChanged: "augur://forge-tracking-changed",
} as const;

/** Cours d'une devise pour la calculatrice (src-tauri/src/calculator.rs), dans l'unité `base`. */
export type CalculatorRate = { id: string; name: string; value: number };
export type CalculatorRates = {
  game: "poe1" | "poe2";
  league: string;
  /** « exalted » (PoE 2) ou « chaos » (PoE 1). */
  base: string;
  rates: CalculatorRate[];
};

/** Suivi d'XP (poe2_core::ledger::xp::SuiviXp) : niveaux lus dans Client.txt. */
export type XpStatus = {
  niveau: number | null;
  niveauZone: number | null;
  /** Multiplicateur d'XP en %. */
  multiplicateur: number | null;
  /** Zone sûre restante : 0 ou 1 = le plus d'XP sans pénalité ; négatif = zone trop haute. */
  marge: number | null;
};

/** Raccourcis de l'overlay, au format « Alt+U », « Ctrl+Shift+F2 », « Escape » (src-tauri/src/shortcuts.rs). */
export type ShortcutSettings = {
  closeOverlay: string;
  upgradeSearch: string;
  priceCheck: string;
  /** Ouvre ou ferme la calculatrice ; vide : aucun raccourci. */
  calculator: string;
  /** Version des raccourcis par défaut (cote passée d'Alt+D à Ctrl+D le 18/12/2026). */
  version?: number;
};

/** Commande de chat envoyée au jeu par une touche (src-tauri/src/chat_commands.rs). */
export type ChatCommand = {
  /** Texte tapé dans le chat ; « @last » au début ou à la fin vise le dernier message privé. */
  text: string;
  /** Raccourci (« F5 », « Ctrl+F2 ») ; vide = aucun. */
  hotkey: string;
  /** Envoyer (Entrée) ; sinon le texte reste dans le chat. */
  send: boolean;
};

/** Commandes proposées par défaut, sans touche (comme Exiled Exchange 2, F5 et F9 en moins). */
export const COMMANDES_PAR_DEFAUT: ChatCommand[] = [
  "/hideout",
  "/exit",
  "@last ty",
  "/invite @last",
  "/tradewith @last",
  "/hideout @last",
].map((text) => ({ text, hotkey: "", send: true }));
export const COMMANDES_MAX = 12;

/** Marque d'un mod de Waystone : à éviter, gênant, voulu. */
export type WaystoneDecision = "danger" | "warning" | "desirable";
/** Contrôle des Waystones (PoE 2) : profil actif et mods marqués par profil (src-tauri/src/settings.rs). */
export type WaystoneSettings = {
  profile: number;
  /** Par profil : texte du mod (chiffres en « # », minuscules) → marque. */
  profiles: Record<string, WaystoneDecision>[];
};
export const WAYSTONES_PAR_DEFAUT: WaystoneSettings = { profile: 0, profiles: [{}, {}, {}] };

/** Cote trade d'un unique ou d'un rare (src-tauri/src/trade_price.rs). */
export type TradePriceCheck = {
  /** Absent quand aucune annonce comparable n'est en ligne. */
  price: PriceEstimate | null;
  total: number;
  /** Résultats sur le site de trade. */
  url: string;
  /** Mods que le site de trade ne sait pas chercher. */
  ignored: string[];
  /** Recherche élargie faute d'annonce avec tous les mods (null : stricte). */
  widened: "moitieDesMods" | "categorie" | null;
  /** Mods exigés au moins, sur le total cherché (recherche élargie). */
  minMods: number;
  totalMods: number;
  /** Mods de l'objet, cochés comme dans cette recherche (poe2_core::cote::ModTrade). */
  mods: TradeMod[];
  /** Cote faite avec les mods choisis par le joueur. */
  custom: boolean;
  /** Recherche sur toutes les bases de la catégorie. */
  anyBase: boolean;
  /** Base de l'objet quand « toutes les bases » est possible (sinon null). */
  base: string | null;
  /** Annonces lues, les moins chères d'abord (absent des anciennes versions du cœur). */
  listings?: TradeListing[];
  /** Annonces de plus de 24 h écartées du prix. */
  staleExcluded?: number;
  /** Prix conseillé pour vendre vite, dans la devise de `price`. */
  sellFast?: number | null;
  /** Recherches trade encore permises par GGG dans la fenêtre la plus serrée, et sa durée (s). */
  searchesLeft?: number | null;
  searchesWindowS?: number | null;
};

/** Une annonce lue sur le site de trade (poe2_core::cote::AnnonceTrade). */
export type TradeListing = {
  amount: number;
  currency: string;
  /** Même prix en Exalted, si la devise est cotée. */
  exalted: number | null;
  /** Mise en ligne (RFC 3339). */
  indexed: string | null;
  ilvl: number | null;
  quality: number | null;
  corrupted: boolean;
  /** Compte du vendeur (« Nom#1234 »), absent des anciennes versions du cœur. */
  seller?: string | null;
  /** Vente immédiate (Instant Buyout) plutôt qu'échange en personne. */
  instant?: boolean;
  /** Message à envoyer au vendeur (échange en personne). */
  whisper?: string | null;
  /** Échange en personne en ligne depuis plus de 24 h (grisé, écarté du prix). */
  stale?: boolean;
};

/** Un mod de l'objet proposé à la cote trade. */
export type TradeMod = {
  text: string;
  /** false : le site de trade ne sait pas chercher cette ligne. */
  searchable: boolean;
  enabled: boolean;
  /** Valeur demandée (« au moins », ou « au plus » pour une réduction) ; null : sans borne. */
  value: number | null;
};

/** Éditeur de la cote (poe2_core::edition) : runes ajoutées et qualité voulue. */
export type Edition = { augments: string[]; qualite: number | null };
export const EDITION_VIDE: Edition = { augments: [], qualite: null };
export const EDITION_AUGMENTS_MAX = 6;
export const EDITION_QUALITE_MAX = 20;
/** Un objet à sertir et ce qu'il ajoute à la classe de l'objet. */
export type Augment = { nom: string; genre: string; niveau: number; lignes: string[] };
/** Ce que l'éditeur peut changer sur l'objet copié. */
export type Editable = { augments: Augment[]; qualite: number; catalyseur: boolean; qualiteModifiable: boolean };

/** Choix du joueur pour un mod, dans l'ordre de `TradePriceCheck.mods`. */
export type TradeModChoice = { enabled: boolean; value: number | null };

/** Jeu actif du sélecteur « POE 1 / POE 2 » (src-tauri/src/game.rs). */
export type Game = "poe1" | "poe2";

/** Cote poe.ninja d'un objet de PoE 1 (poe2_core::poe1::ninja::Cote). */
export type Poe1Price = {
  chaos: number;
  chaosMax: number | null;
  divine: number | null;
  annonces: number | null;
  liens: number | null;
};

/** Objet de PoE 1 copié en jeu, pour l'overlay (src-tauri/src/poe1_items.rs). */
export type Poe1ItemInfo = {
  name: string | null;
  base: string;
  itemClass: string | null;
  rarity: string;
  itemLevel: number | null;
  links: number;
  influences: string[];
  corrupted: boolean;
  mods: string[];
  price: Poe1Price | null;
  priceNote: string | null;
  tradeSummary: string[];
  league: string;
};

/** Ligne de comparaison de Path of Building (src-tauri/src/poe1_calc.rs). */
export type Poe1Line = {
  label: string;
  before: number;
  after: number;
  lowerIsBetter: boolean;
};

/** « Cet objet est-il mieux ? » en PoE 1, calculé par Path of Building embarqué. */
export type Poe1Evaluation = {
  delta: ItemDelta;
  /** Autres emplacements essayés (second anneau, autre main). */
  others: ItemDelta[];
  lines: Poe1Line[];
  pobVersion: string;
};

/** Réglages propres à PoE 1 (ceux de PoE 2 sont à la racine de Settings). */
export type GameSettings = {
  clientLogPath: string | null;
  league: string | null;
  /** Budget de la recherche d'upgrades PoE 1 ; null : sans limite. */
  upgradeBudget?: number | null;
  /** Devise du budget PoE 1 : « chaos » (défaut) ou « divine ». */
  upgradeBudgetCurrency?: string | null;
};

/** Affichage de l'overlay, commun aux deux jeux (src-tauri/src/settings.rs). */
export type OverlaySettings = {
  /** Version compacte : verdict, gain principal, prix et alertes seulement. */
  compact: boolean;
  /** Taille en pour cent, de 80 à 150. */
  scale: number;
  /** Épinglé : ne se ferme plus quand le curseur s'éloigne, garde sa place. */
  pinned: boolean;
  /** Dernière place de l'overlay épinglé (pixels physiques). */
  pinnedPosition?: [number, number] | null;
  /** Bandeau Atlas Ledger en haut de l'écran pendant une session ; absent des anciens cœurs : activé. */
  ledgerBanner?: boolean;
  /** Dernière place de la calculatrice (pixels physiques). */
  calculatorPosition?: [number, number] | null;
};

export const OVERLAY_SCALE_MIN = 80;
export const OVERLAY_SCALE_MAX = 150;
export const OVERLAY_PAR_DEFAUT: OverlaySettings = {
  compact: false,
  scale: 100,
  pinned: false,
  pinnedPosition: null,
  ledgerBanner: true,
};

export type Settings = {
  betaChannel: boolean;
  clientLogPath: string | null;
  /** Ligue poe.ninja des prix de la Forge ; null : ligue par défaut (DEFAULT_LEAGUE). */
  league: string | null;
  shortcuts: ShortcutSettings;
  /** Budget de la recherche d'upgrades ; null : sans limite. */
  upgradeBudget: number | null;
  /** Devise du budget PoE 2 : « exalt » (défaut), « chaos » ou « divine ». */
  upgradeBudgetCurrency?: string | null;
  /** Alt+U cherche l'objet du personnage cible (quand il en a un pour l'emplacement). */
  upgradeSearchTarget?: boolean;
  /** Jeu actif ; les champs ci-dessus sans préfixe sont ceux de PoE 2. */
  game: Game;
  poe1: GameSettings;
  /** Absent des anciennes versions du cœur : OVERLAY_PAR_DEFAUT. */
  overlay?: OverlaySettings;
  /** Langue de l'interface (absente des anciennes versions du cœur : français). */
  language?: Langue;
  /** Cote trade de PoE 2 (absente des anciennes versions du cœur : COTE_PAR_DEFAUT). */
  priceCheck?: PriceCheckSettings;
  /** Commandes de chat (absentes des anciennes versions du cœur : COMMANDES_PAR_DEFAUT). */
  chatCommands?: ChatCommand[];
  /** Contrôle des Waystones (absent des anciennes versions du cœur : WAYSTONES_PAR_DEFAUT). */
  waystones?: WaystoneSettings;
  /** Contrôle des cartes de PoE 1 (absent des anciennes versions du cœur : WAYSTONES_PAR_DEFAUT). */
  maps?: WaystoneSettings;
  /** Démarrage automatique (absent des anciennes versions du cœur : "off"). */
  autostart?: AutoStart;
};

/** Démarrage automatique : coupé, avec Windows (réduit), ou au lancement du jeu (veille). */
export type AutoStart = "off" | "windows" | "game";
export const DEMARRAGES: readonly AutoStart[] = ["off", "windows", "game"];

/** Réglages de la cote trade Alt+D (PoE 2), comme Exiled Exchange 2. */
export type PriceCheckSettings = {
  /** Ligue privée (« My League (PL12345) ») : remplace la ligue souhaitée pour la cote seulement. */
  privateLeague: string | null;
  /** Nom de compte (« Nom#1234 » ou « Nom ») : ses annonces sont écartées du prix. */
  accountName: string | null;
  /** Mods cherchés à (100 − marge) % de leur valeur ; 0 = valeur exacte. */
  statMargin: number;
  /** Devise des prix sous une divine. */
  currency: "exalted" | "chaos";
  /** Vendeurs cherchés (absent des anciennes versions du cœur : les deux). */
  sellers?: PriceSellers;
};

/** Vendeurs du site de trade PoE 2 : « Instant Buyout and In Person », « Instant Buyout », en personne. */
export type PriceSellers = "both" | "instant" | "inPerson";
export const VENDEURS: readonly PriceSellers[] = ["both", "instant", "inPerson"];
/** Libellés repris du site de trade (termes du jeu, en anglais des deux côtés). */
export const VENDEURS_LIBELLES: Record<PriceSellers, string> = {
  both: "Instant Buyout and In Person",
  instant: "Instant Buyout",
  inPerson: "In Person",
};

export const COTE_PAR_DEFAUT: PriceCheckSettings = {
  privateLeague: null,
  accountName: null,
  statMargin: 20,
  currency: "exalted",
  sellers: "both",
};
export const COTE_MARGE_MAX = 50;

/** Recherche d'upgrades ouverte dans le navigateur (Alt+U). */
/** Recherche « crafter ou acheter » de Forge, ouverte dans le navigateur. */
export type ForgeBuySearch = {
  url: string;
  /** Nombre de filtres de stats posés. */
  filtres: number;
  /** Lignes de mods voulus que le site de trade ne sait pas chercher. */
  ignorees: string[];
};
export type UpgradeSearch = {
  url: string;
  /** Stats pondérées, de la plus forte à la plus faible. */
  stats: string[];
  /** Le DPS a compté ; sinon la défense seule. */
  withDps: boolean;
};

/** Doit rester égale à DEFAULT_LEAGUE (src-tauri/src/settings.rs). */
export const DEFAULT_LEAGUE = "Conquerors of Wraeclast";
/** Doit rester égale à DEFAULT_LEAGUE_POE1 (src-tauri/src/settings.rs). */
export const DEFAULT_LEAGUE_POE1 = "Standard";

/** État du suivi de Client.txt (apps/desktop/src-tauri/src/client_log.rs). */
export type ClientLogStatus = {
  path: string | null;
  watching: boolean;
  lastZone: ZoneChanged | null;
  searched: string[];
};

/** Session de mesures (apps/desktop/src-tauri/src/measures.rs). */
export type MeasureCounts = {
  items: number;
  pobCodes: number;
  zones: number;
  notes: number;
};
export type MeasureExport = {
  jsonPath: string;
  markdownPath: string;
  counts: MeasureCounts;
};
export type MeasureStatus = {
  active: boolean;
  startedAt: string | null;
  counts: MeasureCounts;
  lastExport: MeasureExport | null;
};

/** Atlas Ledger : bilan calculé par poe2-core (crates/poe2-core/src/ledger/session.rs). */
export type ZoneKind = "map" | "hideout" | "ville" | "carrefour" | "autre";
export type LedgerMapRun = {
  areaId: string;
  nom: string | null;
  niveau: number;
  graine: number;
  debut: number;
  fin: number;
  dureeActive: number;
  entrees: number;
  sousZones: number;
};
export type LedgerTime = {
  map: number;
  hideout: number;
  ville: number;
  autre: number;
};
export type LedgerSummary = {
  debut: number | null;
  fin: number | null;
  temps: LedgerTime;
  maps: LedgerMapRun[];
  mapsParHeure: number | null;
  dureeMoyenneMap: number | null;
  zoneCourante: string | null;
  typeZoneCourante: ZoneKind | null;
};
/** Stratégie étiquetée par le joueur (apps/desktop/src-tauri/src/ledger_store.rs). */
export type LedgerStrategy = {
  waystoneTier: number | null;
  tablets: string[];
  mechanics: string[];
  note: string;
};
export type LedgerStatus = {
  active: boolean;
  startedAt: string | null;
  strategy: LedgerStrategy;
  summary: LedgerSummary | null;
  lastSavedId: number | null;
  storageError: string | null;
};
export type LedgerSessionRow = {
  id: number;
  startedAt: string;
  endedAt: string;
  strategy: LedgerStrategy;
  maps: number;
  totalSecs: number;
  mapSecs: number;
  mapsPerHour: number | null;
  avgMapSecs: number | null;
};
export type LedgerSession = {
  id: number;
  startedAt: string;
  endedAt: string;
  strategy: LedgerStrategy;
  summary: LedgerSummary;
};

/** Personnage importé d'un code Path of Building (apps/desktop/src-tauri/src/character.rs). */
export type GemInfo = { name: string; level: number; quality: number };
/** Compétence du build proposée pour le calcul du DPS (PoE 2). */
export type SkillChoice = { group: number; index: number; name: string; level: number; selected: boolean };
export type CharacterInfo = {
  summary: CharacterSummary;
  importedAt: string;
  skill: GemInfo | null;
  supports: string[];
  skillSupported: boolean;
  equippedSlots: string[];
  passives: number;
  treeVersion: string | null;
  /** Compétences que le joueur peut choisir pour le DPS (PoE 2, sinon vide). */
  skills?: SkillChoice[];
  /** La compétence comparée a été choisie par le joueur (sinon automatique). */
  skillChosen?: boolean;
};

/** Écart actuel → cible (apps/desktop/src-tauri/src/gap.rs). */
export type GapResistance = {
  element: "fire" | "cold" | "lightning" | "chaos";
  value: number;
  cap: number | null;
};
export type BuildNumbers = {
  skill: string | null;
  dps: number | null;
  ehp: number | null;
  life: number | null;
  energyShield: number | null;
  resistances: GapResistance[];
};
/** Ce qu'un changement vers la cible fait gagner à chaque ligne (après − avant). */
export type LeverGains = {
  dps: number | null;
  ehp: number | null;
  life: number | null;
  energyShield: number | null;
  resistances: GapResistance[];
};
/** Changement vers la cible essayé seul sur le personnage actuel. */
export type GapLever = (
  | { kind: "item"; slot: string; item: string | null; mods: string[] }
  | { kind: "support"; skill: string; support: string }
  | { kind: "passive"; lines: string[] }
) & { gains: LeverGains };
export type GapLevers = {
  source: "augur" | "pob";
  /** PoE 1 : seuls les objets sont chiffrés (Path of Building). */
  itemsOnly: boolean;
  levers: GapLever[];
};
export type GapStatus = "reached" | "improve" | "otherItem" | "empty";
export type GapItem = {
  /** Emplacement PoB (« Helmet », « Ring 1 »…). */
  slot: string;
  current: string | null;
  target: string | null;
  targetUnique: boolean;
  status: GapStatus;
  targetMods: number;
  missingMods: string[];
  weakerMods: { target: string; current: string }[];
};
export type GapReport = {
  numbers: {
    source: "augur" | "pob";
    approximate: boolean;
    current: BuildNumbers;
    target: BuildNumbers;
  };
  otherClass: boolean;
  currentClass: string;
  targetClass: string;
  items: GapItem[];
  missingSkills: string[];
  missingSupports: { skill: string; support: string }[];
  passives: {
    toTake: number;
    toRemove: number;
    current: number;
    target: number;
  };
};

/** Craft proposé selon budget (crates/poe2-core/src/forge/proposition.rs). */
export type CraftModTarget = {
  /** Mod de la cible. */
  cible: string;
  /** Valeur minimale obtenue (palier le plus faible accepté). */
  minimum: string;
  /** Ligne actuelle remplacée (mod plus faible) ; null : mod ajouté. */
  remplace: string | null;
};
export type CraftProposed = {
  mods: CraftModTarget[];
  coutMoyen: number;
  coutMedian: number | null;
  coutP90: number | null;
  chanceBudget: number | null;
  gainDps: number | null;
  gainEhp: number;
  gain: number;
  gainEspere: number;
  premiereEtape: string | null;
  peutAbimer: boolean;
  demande: ForgePlanRequest;
};
export type CraftProposal = {
  emplacement: string;
  objet: string;
  base: string;
  ilvl: number;
  ilvlSuppose: boolean;
  budget: number;
  /** Sans personnage cible : les mods de la base qui rapportent le plus. */
  sansCible: boolean;
  crafts: CraftProposed[];
  candidats: number;
  moinsCher: number | null;
  atteints: string[];
  horsBase: string[];
  nonReconnus: string[];
  dpsCalcule: boolean;
  approximatif: boolean;
};

/** Craft généré depuis la cible (crates/poe2-core/src/forge/generation.rs). */
export type GeneratedMod = {
  cible: string;
  minimum: string;
  prefixe: boolean;
  /** Le niveau d'objet ne permet pas d'atteindre 90 % de la cible. */
  plafonne: boolean;
};
export type GeneratedModDropped = {
  cible: string;
  raison:
    | "horsBase"
    | { exclusion: { avec: string } }
    | { tropDeMods: { prefixe: boolean; maximum: number } };
};
export type GeneratedVariant = {
  /** Rangs dans `mods` des mods visés. */
  mods: number[];
  sans: string[];
  coutMoyen: number;
  coutMedian: number | null;
  coutP90: number | null;
  chanceBudget: number | null;
  gainDps: number | null;
  gainEhp: number | null;
  gain: number | null;
  premiereEtape: string | null;
  demande: ForgePlanRequest;
};
export type CraftGeneration = {
  emplacement: string;
  objet: string;
  base: string;
  baseId: string;
  classe: string;
  depuisObjet: boolean;
  ilvl: number;
  ilvlSuppose: boolean;
  budget: number;
  mods: GeneratedMod[];
  ecartes: GeneratedModDropped[];
  realiste: boolean;
  complet: GeneratedVariant | null;
  allegees: GeneratedVariant[];
  porte: string | null;
  dpsCalcule: boolean;
  approximatif: boolean;
};

/** Plan de craft du build entier (crates/poe2-core/src/forge/plan_build.rs). */
export type BuildCraftAction =
  | { type: "atteint" }
  | { type: "acheterUnique"; nom: string }
  | { type: "ameliorer"; craft: CraftProposed }
  | { type: "crafterNeuf"; base: string; baseId: string; ilvl: number; variante: GeneratedVariant; realiste: boolean }
  | { type: "impossible"; raison: string };
export type BuildCraftPiece = {
  emplacement: string;
  cible: string | null;
  porte: string | null;
  action: BuildCraftAction;
  cout: number | null;
  gain: number | null;
  rang: number | null;
  dansBudget: boolean;
  autreCout: number | null;
  autreGain: number | null;
};
export type BuildCraftPlan = {
  budget: number;
  pieces: BuildCraftPiece[];
  coutDansBudget: number;
  coutTotal: number;
  gainDansBudget: number;
  uniquesAAcheter: number;
};
export type BuildCraftProgress = { done: number; total: number; slot: string };

/** Craft généré et plan du build pour PoE 1 (crates/poe2-core/src/poe1/forge/generation.rs, plan_build.rs) : coûts en Chaos. */
export type GeneratedVariantPoe1 = Omit<GeneratedVariant, "demande"> & { demande: ForgePoe1Request };
export type CraftGenerationPoe1 = Omit<CraftGeneration, "complet" | "allegees" | "dpsCalcule" | "approximatif"> & {
  complet: GeneratedVariantPoe1 | null;
  allegees: GeneratedVariantPoe1[];
  influence: string | null;
  gainInconnu: boolean;
};
export type BuildCraftActionPoe1 =
  | { type: "atteint" }
  | { type: "acheterUnique"; nom: string }
  | { type: "ameliorer"; craft: CraftProposedPoe1 }
  | { type: "crafterNeuf"; base: string; baseId: string; ilvl: number; variante: GeneratedVariantPoe1; realiste: boolean }
  | { type: "impossible"; raison: string };
export type BuildCraftPiecePoe1 = Omit<BuildCraftPiece, "action"> & { action: BuildCraftActionPoe1 };
export type BuildCraftPlanPoe1 = Omit<BuildCraftPlan, "pieces"> & { pieces: BuildCraftPiecePoe1[] };

/** Répartition d'un budget sur l'équipement porté (crates/poe2-core/src/forge/repartition.rs). */
export type GearBudgetPart<C = CraftProposed> = {
  emplacement: string;
  objet: string;
  base: string;
  /** Craft retenu (null : rien sur cette pièce). */
  craft: C | null;
  /** Meilleur craft de la pièce seule, s'il diffère du craft retenu. */
  meilleurSeul: C | null;
  options: number;
  moinsCher: number | null;
  raison: string | null;
  approximatif: boolean;
  /** Achat retenu à la place d'un craft (site de trade). */
  achat: GearBudgetBuy | null;
  /** Achat le plus rentable trouvé, quand il n'est pas retenu. */
  meilleurAchat: GearBudgetBuy | null;
  /** Objets en vente comparés pour cette pièce. */
  achats: number;
};
/** Objet en vente comparé au craft (répartition d'un budget). */
export type GearBudgetBuy = {
  objet: string;
  base: string;
  lignes: string[];
  /** Prix dans la monnaie des calculs (Exalted en PoE 2, Chaos en PoE 1). */
  prix: number;
  /** Prix demandé par le vendeur, dans sa devise. */
  montant: number;
  devise: string;
  gainDps: number | null;
  gainEhp: number;
  gain: number;
  vendeur: string | null;
  whisper: string | null;
  instant: boolean;
  approximatif: boolean;
};
export type GearBudgetSplit<C = CraftProposed> = {
  budget: number;
  parts: GearBudgetPart<C>[];
  cout: number;
  gain: number;
  coutSansLimite: number;
  gainSansLimite: number;
  dpsCalcule: boolean;
  /** Achats comparés au craft (site de trade interrogé). */
  avecAchats: boolean;
  /** Le site de trade a arrêté la recherche (limite GGG, réseau). */
  achatsInterrompus: string | null;
};

/** Objet porté que le craft proposé sans cible sait reprendre. */
export type CraftSlot = {
  emplacement: string;
  objet: string;
  base: string;
  /** Classe d'objet du jeu (« Helmets »). */
  classe: string;
};

/** Craft proposé selon budget, PoE 1 (poe1::forge::proposition) : montants en Chaos. */
export type CraftProposedPoe1 = Omit<CraftProposed, "demande"> & { demande: ForgePoe1Request };
export type CraftProposalPoe1 = {
  emplacement: string;
  objet: string;
  base: string;
  ilvl: number;
  ilvlSuppose: boolean;
  influence: string | null;
  budget: number;
  crafts: CraftProposedPoe1[];
  candidats: number;
  moinsCher: number | null;
  atteints: string[];
  horsBase: string[];
  nonReconnus: string[];
  /** Path of Building n'a pas pu essayer certains objets : gain compté nul. */
  gainInconnu: boolean;
};

/** Quel mod reforger : un mod d'un rare porté et ce que coûterait sa perte (en %). */
export type ReforgeMod = {
  texte: string;
  cote: "prefix" | "suffix" | null;
  palier: number | null;
  fracture: boolean;
  /** Mod de l'établi (PoE 1). */
  etabli: boolean;
  perteDps: number | null;
  perteEhp: number;
  perte: number;
  /** Forge : l'objet porté comme départ, les autres mods à garder (PoE 2). */
  demande: ForgePlanRequest | null;
};
export type ReforgeItem = {
  emplacement: string;
  objet: string;
  base: string;
  /** Du moins coûteux au plus coûteux à perdre ; les fracturés à la fin. */
  mods: ReforgeMod[];
  dpsCalcule: boolean;
  approximatif: boolean;
};

/** Objet copié face à l'objet cible de son emplacement (overlay). */
export type TargetProgress = {
  slot: string;
  target: string | null;
  targetUnique: boolean;
  status: GapStatus;
  reached: number;
  total: number;
  missingMods: string[];
  weakerMods: { target: string; current: string }[];
  currentReached: number | null;
};
/** Recherche de l'objet cible ouverte (Alt+U « vers la cible »). */
export type TargetSearch = {
  url: string;
  slot: string;
  unique: string | null;
  filters: string[];
  ignored: string[];
};

/** Forge (crates/poe2-core/src/forge/atelier.rs, prix.rs, ninja.rs, solveur/plan.rs). */
export type ForgeSlot = "prefix" | "suffix";
export type ForgeRarity = "normal" | "magic" | "rare";
export type ForgeAttribution = {
  source: string;
  licence: string;
  dateReleve: string;
  repoeVersion: string;
};
export type ForgeBase = {
  id: string;
  nom: string;
  classe: string;
  niveauDrop: number;
  page: string;
  /** Aucun poids mesuré pour cette classe : tous les mods au même poids. */
  approximatif?: boolean;
  /** Mods au plus par côté : 3, 2 pour un joyau, 1 pour un flacon ou un charme. */
  maxParCote?: number;
};
export type ForgeTier = {
  tier: number;
  niveau: number;
  texte: string;
  poids: number;
};
export type ForgeAffix = {
  group: number;
  family: number;
  slot: ForgeSlot;
  libelle: string;
  part: number;
  /** Posé seulement par une Essence ou un Alloy à ce niveau d'objet. */
  essence: boolean;
  /** Mod de liche : posé seulement par un os abyssal (Désécration). */
  desecre?: boolean;
  /** Mod « Conquerors » : posé seulement par le Reforge d'un Bloodmark (Bloodvial). */
  conquerant?: boolean;
  paliers: ForgeTier[];
  /** Natures que l'on peut exiger pour ce mod sur cette base (vide ou absent : aucun choix). */
  natures?: ForgeNature[];
  /** Groupes d'exclusion du mod : deux voulus qui en partagent un s'excluent. */
  groupes?: number[];
  /** Famille du mod, écrite sur sa ligne (absente : déduite des autres champs). */
  origine?: ForgeOrigine;
  /** Influence d'un mod d'influence (PoE 1 : « Shaper », « Hunter »…). */
  influence?: string;
};
/** Famille d'un mod dans la Forge : d'où il vient sur cette base. */
export type ForgeOrigine =
  | "base"
  | "essence"
  | "desecre"
  | "breach"
  | "conquerant"
  | "influence"
  | "fossile"
  | "voile";
/** Nature exigée d'un mod voulu sur l'objet fini (absente : peu importe). */
export type ForgeNature = "fracture" | "desacralise" | "essence";
export type ForgeAffixes = {
  baseId: string;
  ilvl: number;
  page: string;
  affixes: ForgeAffix[];
  sansPoids: { id: string; slot: ForgeSlot; niveau: number }[];
  attribution: ForgeAttribution;
  /** Runes d'Expedition à influence qu'on peut sertir sur cette base. */
  runes?: ForgeRune[];
  /** Rune sertie pour ces affixes. */
  rune?: string;
  /** Châsse d'Augment (Serle's Triumph, châsse en plus par Vaal Orb). */
  augment?: boolean;
  /** Arme martiale (qualité par Whetstone et Vaal Blacksmith's Infuser). */
  martiale?: boolean;
};
/** Rune d'Expedition à influence : ses mods (« Can roll Soul modifiers ») entrent dans le pool. */
export type ForgeRune = { id: string; nom: string; influence: string };
/** Forge PoE 1 (crates/poe2-core/src/poe1/forge, apps/desktop/src-tauri/src/forge_poe1.rs). */
export type ForgePoe1Base = {
  id: string;
  nom: string;
  classe: string;
  niveauDrop: number;
  implicites: string[];
  influences: string[];
  /** Mods au plus par côté : 3, 2 pour un joyau, 1 pour un flacon ou une teinture. */
  maxParCote?: number;
};
export type ForgePoe1Affixes = {
  baseId: string;
  ilvl: number;
  influence: string | null;
  affixes: ForgeAffix[];
};
export type ForgePoe1Request = {
  baseId: string;
  ilvl: number;
  influence: string | null;
  voulus: ForgeWanted[];
  /** Prix en Chaos (cote ou saisie) : le plan conseillé en dépend. */
  prix?: Record<string, number>;
  /** Texte d'un objet en possession (Ctrl+Alt+C) d'où le plan conseillé repart ; null : objet neuf. */
  objetDepart?: string | null;
  /** Dominance des implicites Eldritch : « exarch » (préfixes) ou « eater » (suffixes) ; null : aucune. */
  eldritch?: "exarch" | "eater" | null;
  /** Base sans influence : l'influence choisie se pose en cours de craft par son Exalted Orb. */
  sansInfluence?: boolean;
  /** Memory Strands de l'objet au départ (0 à 100). */
  brins?: number;
  /** Mode « Je n'ai que… » : quantité possédée par monnaie (nom poe.ninja). */
  stock?: Record<string, number> | null;
};
export type ForgePoe1Conso = { nom: string; quantite: number };
export type ForgePoe1Method = {
  id: string;
  nom: string;
  genre: "alteration" | "chaos" | "alchimie" | "essence" | "fossile";
  chance: number;
  monnaies: ForgePoe1Conso[];
  note: string;
  /** Craft d'établi qui finit l'objet, payé une fois. */
  finition: { texte: string; monnaies: ForgePoe1Conso[] } | null;
  /** Mode « Je n'ai que… » : essais que le stock permet et chance d'en réussir un. */
  chanceStock?: { essais: number; chance: number; limite: string | null };
};
/** Plan au coût moyen minimal (Regal, Exalted, Annulment, metamods, établi). */
export type ForgePoe1Plan = {
  coutMoyen: number;
  /** Première action, sur l'objet Normal. */
  depart: string;
  /** Actions utilisées et leur nombre moyen, de la plus fréquente à la moins fréquente. */
  actions: { action: string; nombre: number }[];
  monnaies: ForgePoe1Conso[];
  sansPrix: string[];
  /** Action conseillée dans chaque situation rencontrée, la plus fréquente d'abord. */
  etapes: ForgePoe1Etape[];
  /** Identifiant de la situation de départ (objet Normal). */
  racine: number;
  /** Lois des relances (Alchemy, Chaos, Essence…) partagées par plusieurs situations. */
  relances: ForgePoe1Issues[];
  /** Dispersion du coût : le plan suivi sur de nombreux crafts simulés (null : pas de simulation). */
  simulation: ForgePoe1Simulation | null;
  /** Mode « Je n'ai que… » : le plan face au stock du joueur. */
  stock?: ForgeStockReport;
};
/** Crafts simulés en suivant le plan PoE 1 (coûts en Chaos, hors prix de la base). */
export type ForgePoe1Simulation = {
  essais: number;
  interrompus: number;
  moyenne: number;
  mediane: number;
  p90: number;
  p99: number;
  /** Coût aux quantiles 0 %, 0,5 %, …, 100 % des crafts aboutis. */
  quantiles: number[];
};
/** Issue de l'action conseillée : situation d'arrivée (null : objet fini) et probabilité. */
export type ForgePoe1Branche = { vers: number | null; probabilite: number };
/** Issues d'une action vers les situations du plan ; les situations trop rares sont regroupées. */
export type ForgePoe1Issues = {
  branches: ForgePoe1Branche[];
  autresIssues: number;
  nombreAutres: number;
};
export type ForgePoe1Etape = {
  rarete: "Normal" | "Magique" | "Rare";
  /** Mods voulus présents (indices dans la liste demandée). */
  voulus: number[];
  /** Mods voulus dont le groupe est pris par un tier trop bas (indices). */
  mauvaisTiers: number[];
  autresPrefixes: number;
  autresSuffixes: number;
  /** Memory Strands restantes, au moins (0 : aucune). */
  brins?: number;
  metamod: string | null;
  /** Mods fracturés par une Fracturing Orb pendant le craft : voulus (indices), autres mods. */
  voulusFractures?: number[];
  autresFractures?: number;
  action: string;
  /** Coût moyen restant jusqu'à l'objet fini, en Chaos. */
  reste: number;
  /** Passages moyens par cette situation sur un craft. */
  passages: number;
  /** Identifiant de la situation (cible des branches). */
  id: number;
  /** Coût d'une utilisation de l'action conseillée, en Chaos. */
  cout: number;
  /** Issues quand l'action refait l'objet : indice dans `relances`. */
  relance: number | null;
  /** Issues sinon (vides avec une relance). */
  issues: ForgePoe1Issues;
};
export type ForgePoe1Result = {
  methodes: ForgePoe1Method[];
  ecartees: { nom: string; raison: string }[];
  plan: ForgePoe1Plan | null;
  /** Mods de l'objet de départ tels que la Forge les a compris ; null : objet neuf. */
  depart: ForgeReadMod[] | null;
};
/** Objet de départ PoE 1 lu par la Forge (poe1::forge::depart). */
export type ForgePoe1StartItem = ForgeStartItem & {
  influence: string | null;
  metamod: string | null;
};
/** `releveA` : heure du relevé poe.ninja (secondes unix). */
export type ForgePoe1Prices = {
  league: string;
  prix: Record<string, number>;
  erreur: string | null;
  releveA: number;
};

/** Conseil de l'overlay pour l'objet en cours de craft, plan PoE 1 suivi (poe1::forge::suivi). */
export type ForgePoe1Tip = {
  baseNom: string;
  rarete: string;
  presents: string[];
  manquants: string[];
  fini: boolean;
  action: string | null;
  /** En Chaos. */
  cout: number | null;
  reste: number | null;
  /** Bilan de l'essai depuis la copie précédente (absent à la première copie). */
  enchainement: ForgeChain | null;
};

/** Essais enchaînés sur l'objet suivi (crates/poe2-core/src/forge/enchainement.rs). */
export type ForgeChain = {
  verdict: "reussi" | "rate" | "atteint" | "memeObjet";
  /** Essais de la série. */
  essais: number;
  /** Dépense estimée de la série (monnaie du plan : Exalted en PoE 2, Chaos en PoE 1). */
  depense: number;
  reste: number | null;
  resteAvant: number | null;
};

/** Plan PoE 1 calculé (src-tauri/src/forge_poe1.rs). */
export type ForgePoe1HistoryEntry = {
  id: number;
  at: number;
  baseNom: string;
  ilvl: number;
  influence: string | null;
  labels: string[];
  /** En Chaos, aux prix du calcul. */
  coutMoyen: number;
  demande: ForgePoe1Request;
};
export type ForgePoe1History = {
  entrees: ForgePoe1HistoryEntry[];
  suivi: number | null;
};
export type ForgeCatalogueEntry = {
  id: string;
  nom: string;
  genre: "base" | "monnaie" | "omen" | "os" | "marque" | "flux" | "rune" | "qualite" | "essence";
};
export type ForgePriceSource = "joueur" | "poeNinja" | "indicatif";
export type ForgeMarket = {
  ligue: string;
  releveA: number;
  prix: Record<string, number>;
  dates: Record<string, number>;
  manquants: string[];
};
export type ForgePrices = {
  corrections: Record<string, number>;
  marche: ForgeMarket | null;
  prix: Record<string, number>;
  sources: Record<string, ForgePriceSource>;
};
export type ForgeWanted = {
  group: number;
  family: number;
  maxTier: number;
  /** Nature exigée sur l'objet fini ; absente : peu importe. */
  nature?: ForgeNature;
};
export type ForgePlanRequest = {
  baseId: string;
  ilvl: number;
  voulus: ForgeWanted[];
  exclues: string[];
  /** Texte d'un objet déjà en possession (Ctrl+Alt+C) d'où repartir ; absent : base neuve. */
  objetDepart?: string | null;
  /** Rune d'Expedition à influence sertie (Medved's Tending…) ; absente : aucune. */
  rune?: string | null;
  /** Mode « Je n'ai que… » : quantité possédée par identifiant (`base_neuve` : bases en réserve). */
  stock?: Record<string, number> | null;
  /** Étapes de finition (Serle's Triumph, qualité, châsse en plus par Vaal Orb). */
  finitions?: ForgeFinitionOptions;
};
export type ForgeFinitionOptions = { serle?: boolean; qualite?: boolean; chasseVaal?: boolean };
/** Étape de finition d'un plan ; `compris` : coût dans le coût espéré. */
export type ForgeFinition = {
  id: string;
  nom: string;
  texte: string;
  cout: number | null;
  compris: boolean;
};
/** Une ressource consommée par le plan, face au stock du joueur. */
export type ForgeStockLine = {
  id: string;
  nom: string;
  /** Quantité possédée ; null : sans limite (bases achetées au besoin). */
  stock: number | null;
  moyenne: number;
  /** Quantité qui suffit 9 crafts sur 10. */
  p90: number;
  /** Part des crafts où le stock de cette ressource ne suffit pas. */
  manque: number;
};
/** Mode « Je n'ai que… » : chance de finir avec le stock et ce que le plan en consomme. */
export type ForgeStockReport = {
  chance: number;
  essais: number;
  lignes: ForgeStockLine[];
  ecartees: string[];
  inutilisees: string[];
  plansCompares: number;
};
export type ForgeItemSummary = {
  rarity: ForgeRarity;
  heldWanted: number[];
  blockedWanted: number[];
  fracturedWanted: number | null;
  /** Voulu présent qui est le mod désacralisé de l'objet (absent : réponse d'avant, ou Forge PoE 1). */
  desecratedWanted?: number | null;
  /** Voulu présent qui est le mod crafted de l'objet (Essence, Alloy…). */
  craftedWanted?: number | null;
  badPrefixes: number;
  badSuffixes: number;
};
export type ForgeActionInfo = {
  id: string;
  label: string;
  unitCost: number;
  isAbandon: boolean;
};
export type ForgeRepeat = {
  selfLoopProbability: number;
  expectedAttempts: number;
  p90Attempts: number;
};
export type ForgeBranch = {
  id: string;
  kind: "success" | "failure";
  label: string;
  probability: number;
  to: string;
  loopback: boolean;
  extraCost: number;
};
export type ForgeActionNode = {
  kind: "action";
  id: string;
  stateKey: string;
  state: ForgeItemSummary;
  expectedVisits: number;
  costToGo: number;
  action: ForgeActionInfo;
  repeat: ForgeRepeat | null;
  branches: ForgeBranch[];
  mergedMinorProbability: number;
  mergedMinorCount: number;
};
export type ForgeTerminalNode = {
  kind: "terminal";
  id: string;
  stateKey: string;
  state: ForgeItemSummary;
  expectedVisits: number;
  costToGo: number;
  result: string;
  note: string | null;
};
export type ForgeShoppingLine = {
  id: string;
  label: string;
  expectedCount: number;
  unitCost: number;
  expectedCost: number;
};
export type ForgeVerify = {
  trials: number;
  meanCost: number;
  medianCost: number;
  p90Cost: number;
  p99Cost: number;
  meanSteps: number;
  meanAbandons: number;
  censored: number;
  /** Coût (hors base neuve) aux quantiles 0 %, 0,5 %, …, 100 % des essais réussis. */
  costQuantiles: number[];
};
export type ForgePlan = {
  baseId: string;
  ilvl: number;
  goal: {
    label: string;
    slot: ForgeSlot;
    group: number;
    familyId: number;
    maxTier: number;
    nature?: ForgeNature;
  }[];
  rootId: string;
  nodes: Record<string, ForgeActionNode | ForgeTerminalNode>;
  expectedCost: number;
  baseCost: number;
  shopping: ForgeShoppingLine[];
  solver: {
    states: number;
    sweeps: number;
    converged: boolean;
    millis: number;
    costFromVisits: number;
  };
  mc: ForgeVerify | null;
  pricesSource: string;
  /** Flux appliqué une fois l'objet du plan obtenu (1.0) : prix compris dans les coûts. */
  flux?: ForgeFluxStep;
};
/** Flux de fin de plan : le mod voulu est crafté sous l'élément `from`, puis converti vers `to`. */
export type ForgeFluxStep = {
  id: string;
  name: string;
  from: "feu" | "froid" | "foudre" | "chaos";
  to: "feu" | "froid" | "foudre" | "chaos";
  text: string;
  cost: number;
};
export type ForgePlanResult = {
  /** Mode « Je n'ai que… » : le plan face au stock du joueur. */
  stock?: ForgeStockReport;
  plan: ForgePlan;
  complet: boolean;
  sansPoids: number;
  poidsApproximatifs?: boolean;
  /** Mods déplacés à la 1.0 qui reprennent leur poids de la 0.5 (coût approximatif). */
  poidsReportes?: number;
  prix: { id: string; prix: number; source: ForgePriceSource }[];
  ligue: string | null;
  attribution: ForgeAttribution;
  /** Mods de l'objet de départ tels que Forge les a compris ; null : base neuve. */
  depart: ForgeReadMod[] | null;
  /** Mod voulu fracturé plus haut en niveau qu'un autre mod voulu : conseil d'en fracturer un plus bas. */
  conseilFracture?: {
    fracture: string;
    niveauFracture: number;
    conseille: string;
    niveauConseille: number;
  };
  finitions?: ForgeFinition[];
};

export type ForgeAdviceOutcome = {
  label: string;
  probability: number;
  kind: "success" | "failure";
  costToGo: number | null;
};
export type ForgeAdvice = {
  stateKey: string;
  state: ForgeItemSummary;
  goalReached: boolean;
  costToGo: number | null;
  action: ForgeActionInfo | null;
  repeat: ForgeRepeat | null;
  outcomes: ForgeAdviceOutcome[];
};
/** Objet copié en jeu suivi sur le plan Forge actif (crates/poe2-core/src/forge/suivi.rs). */
export type ForgeReadMod = {
  texte: string;
  slot: ForgeSlot;
  voulu: number | null;
  tierTropBas: boolean;
  reconnu: boolean;
  /** Mod connu de la base mais sans poids mesuré (nouveau mod de la 1.0) : compté comme mauvais mod. */
  sansPoids: boolean;
  fracture: boolean;
};
export type ForgeTip = {
  baseNom: string;
  labels: string[];
  coutPlan: number;
  mods: ForgeReadMod[];
  ilvlObjet: number | null;
  ilvlPlan: number;
  conseil: ForgeAdvice;
  /** Bilan de l'essai depuis la copie précédente (absent à la première copie). */
  enchainement: ForgeChain | null;
  /** Flux à appliquer une fois l'objectif atteint (absent : l'objet est fini). */
  finition?: ForgeFluxStep;
  /** Un autre mod que le Flux sait convertir est sur l'objet : il tirera l'un des deux au hasard. */
  fluxAuHasard?: boolean;
};
/** Objet de départ collé dans le panneau, lu par Forge (atelier::analyser_objet). */
export type ForgeStartItem = {
  baseId: string;
  baseNom: string;
  classe: string;
  ilvl: number | null;
  rarete: ForgeRarity;
  mods: ForgeReadMod[];
};
export type ForgeTracking = { baseNom: string; ilvl: number; labels: string[] };
/** Plans calculés (crates/poe2-core/src/forge/historique.rs). */
export type ForgeHistoryEntry = {
  id: number;
  calculeA: number;
  demande: ForgePlanRequest;
  baseNom: string;
  labels: string[];
  cout: number;
};
export type ForgeHistory = {
  entrees: ForgeHistoryEntry[];
  suivi: number | null;
};

export function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export function isAppError(value: unknown): value is AppError {
  return (
    typeof value === "object" &&
    value !== null &&
    "code" in value &&
    "message" in value
  );
}

/** Diagnostic de Réglages (apps/desktop/src-tauri/src/commands.rs). */
export type Diagnostic = { resume: string; journal: string[] };

/** Ticket de bug prérempli (apps/desktop/src-tauri/src/bug_report.rs). */
export type BugReport = {
  titre: string;
  module: string;
  etapes: string;
  attendu: string;
  objet: string;
  diagnostic: string;
};

/** Ticket d'idée prérempli (apps/desktop/src-tauri/src/bug_report.rs). */
export type IdeaReport = {
  titre: string;
  module: string;
  idee: string;
  pourquoi: string;
};

export const commands = {
  parseClipboardItem: (text: string) =>
    invoke<ParsedItem>("parse_clipboard_item", { text }),
  getOverlayState: () => invoke<OverlayState>("get_overlay_state"),
  /** Overlay : premier résultat affiché pour l'objet copié (chrono de performance). */
  overlayReady: () => invoke<void>("overlay_ready"),
  hideOverlay: () => invoke<void>("hide_overlay"),
  fitOverlay: (width: number, height: number) =>
    invoke<boolean>("fit_overlay", { width, height }),
  setOverlayDisplay: (compact: boolean, scale: number) =>
    invoke<Settings>("set_overlay_display", { compact, scale }),
  setOverlayPinned: (pinned: boolean) =>
    invoke<Settings>("set_overlay_pinned", { pinned }),
  setLedgerBanner: (enabled: boolean) =>
    invoke<Settings>("set_ledger_banner", { enabled }),
  setAutostart: (mode: AutoStart) => invoke<Settings>("set_autostart", { mode }),
  openMainWindow: () => invoke<void>("open_main_window"),
  checkForUpdate: () => invoke<UpdateInfo | null>("check_for_update"),
  installUpdate: () => invoke<void>("install_update"),
  getSettings: () => invoke<Settings>("get_settings"),
  getLanguage: () => invoke<Langue>("get_language"),
  setLanguage: (language: Langue) =>
    invoke<Settings>("set_language", { language }),
  setGame: (game: Game) => invoke<Settings>("set_game", { game }),
  getPoe1ItemInfo: () => invoke<Poe1ItemInfo>("get_poe1_item_info"),
  evaluatePoe1Item: () => invoke<Poe1Evaluation>("evaluate_poe1_item"),
  openPoe1TradeSearch: () => invoke<string>("open_poe1_trade_search"),
  setUpdateChannel: (beta: boolean) =>
    invoke<Settings>("set_update_channel", { beta }),
  getClientLogStatus: () => invoke<ClientLogStatus>("get_client_log_status"),
  setClientLogPath: (path: string | null) =>
    invoke<Settings>("set_client_log_path", { path }),
  getLeagues: () => invoke<string[]>("get_leagues"),
  setLeague: (league: string | null) =>
    invoke<Settings>("set_league", { league }),
  setPriceCheck: (priceCheck: PriceCheckSettings) =>
    invoke<Settings>("set_price_check", { priceCheck }),
  /** Budget du jeu actif (PoE 2 : exalts, chaos ou divines ; PoE 1 : chaos ou divines). */
  setUpgradeBudget: (
    budget: number | null,
    currency: "exalt" | "chaos" | "divine" | null = null,
  ) => invoke<Settings>("set_upgrade_budget", { budget, currency }),
  setShortcuts: (shortcuts: ShortcutSettings) =>
    invoke<Settings>("set_shortcuts", { shortcuts }),
  /** Commandes de chat sur une touche (src-tauri/src/chat_commands.rs). */
  getXpStatus: () => invoke<XpStatus>("get_xp_status"),
  setXpLevel: (level: number) => invoke<XpStatus>("set_xp_level", { level }),
  setChatCommands: (commands: ChatCommand[]) =>
    invoke<Settings>("set_chat_commands", { commands }),
  /** Marques des mods : Waystones (PoE 2) ou cartes (`game` = poe1). */
  setWaystoneCheck: (waystones: WaystoneSettings, game: Game = "poe2") =>
    invoke<Settings>("set_waystone_check", { waystones, game }),
  getMeasureStatus: () => invoke<MeasureStatus>("get_measure_status"),
  startMeasureSession: () => invoke<MeasureStatus>("start_measure_session"),
  stopMeasureSession: () => invoke<MeasureStatus>("stop_measure_session"),
  addMeasureNote: (text: string) =>
    invoke<MeasureStatus>("add_measure_note", { text }),
  copyMeasureExport: () => invoke<void>("copy_measure_export"),
  getDiagnostic: () => invoke<Diagnostic>("get_diagnostic"),
  copyDiagnostic: () => invoke<void>("copy_diagnostic"),
  openBugReport: (report: BugReport) =>
    invoke<{ truncated: boolean; copied: boolean }>("open_bug_report", {
      report,
    }),
  openIdea: (report: IdeaReport) =>
    invoke<{ truncated: boolean; copied: boolean }>("open_idea", { report }),
  getLedgerStatus: () => invoke<LedgerStatus>("get_ledger_status"),
  startLedgerSession: () => invoke<LedgerStatus>("start_ledger_session"),
  stopLedgerSession: () => invoke<LedgerStatus>("stop_ledger_session"),
  setLedgerStrategy: (id: number | null, strategy: LedgerStrategy) =>
    invoke<LedgerStatus>("set_ledger_strategy", { id, strategy }),
  listLedgerSessions: (limit: number) =>
    invoke<LedgerSessionRow[]>("list_ledger_sessions", { limit }),
  getLedgerSession: (id: number) =>
    invoke<LedgerSession>("get_ledger_session", { id }),
  deleteLedgerSession: (id: number) =>
    invoke<void>("delete_ledger_session", { id }),
  getCharacter: () => invoke<CharacterInfo | null>("get_character"),
  importPobCode: (code: string) =>
    invoke<CharacterInfo>("import_pob_code", { code }),
  clearCharacter: () => invoke<void>("clear_character"),
  /** Compétence du DPS (PoE 2) ; `null` : retour au choix automatique. */
  setMainSkill: (choice: { group: number; index: number } | null) =>
    invoke<CharacterInfo>("set_main_skill", { group: choice?.group ?? null, index: choice?.index ?? null }),
  getTarget: () => invoke<CharacterInfo | null>("get_target"),
  importTargetCode: (code: string) =>
    invoke<CharacterInfo>("import_target_code", { code }),
  clearTarget: () => invoke<void>("clear_target"),
  getGap: () => invoke<GapReport | null>("get_gap"),
  getGapLevers: () => invoke<GapLevers | null>("get_gap_levers"),
  getTargetProgress: () => invoke<TargetProgress | null>("get_target_progress"),
  rankReforgeMods: () => invoke<ReforgeItem[]>("rank_reforge_mods"),
  proposeCraft: (slot: string, budget: number, target = true) =>
    invoke<CraftProposal>("propose_craft", { slot, budget, target }),
  getCraftSlots: () => invoke<CraftSlot[]>("get_craft_slots"),
  openSlotUpgradeSearch: (slot: string, budget: number | null) =>
    invoke<UpgradeSearch>("open_slot_upgrade_search", { slot, budget }),
  generateCraft: (slot: string, budget: number, options: { ilvl: number | null; baseId: string | null; fromCopied: boolean }) =>
    invoke<CraftGeneration>("generate_craft", { slot, budget, ...options }),
  openBaseTrade: (baseId: string, ilvl: number, chassesMin?: number) =>
    invoke<string>("open_base_trade", { baseId, ilvl, chassesMin: chassesMin ?? null }),
  planBuildCraft: (budget: number) => invoke<BuildCraftPlan>("plan_build_craft", { budget }),
  getBuildCraftProgress: () => invoke<BuildCraftProgress>("get_build_craft_progress"),
  cancelBuildCraft: () => invoke<void>("cancel_build_craft"),
  splitGearBudget: (budget: number, buy: boolean) => invoke<GearBudgetSplit>("split_gear_budget", { budget, buy }),
  splitGearBudgetPoe1: (budget: number, buy: boolean) =>
    invoke<GearBudgetSplit<CraftProposedPoe1>>("split_gear_budget_poe1", { budget, buy }),
  openSlotUpgradeSearchPoe1: (slot: string, budget: number | null) =>
    invoke<UpgradeSearch>("open_slot_upgrade_search_poe1", { slot, budget }),
  generateCraftPoe1: (slot: string, budget: number, options: { ilvl: number | null; baseId: string | null; fromCopied: boolean }) =>
    invoke<CraftGenerationPoe1>("generate_craft_poe1", { slot, budget, ...options }),
  planBuildCraftPoe1: (budget: number) => invoke<BuildCraftPlanPoe1>("plan_build_craft_poe1", { budget }),
  openBaseTradePoe1: (baseId: string, ilvl: number) => invoke<string>("open_base_trade_poe1", { baseId, ilvl }),
  openTargetSearch: (slot: string | null) =>
    invoke<TargetSearch>("open_target_search", { slot }),
  setUpgradeSearchTarget: (enabled: boolean) =>
    invoke<Settings>("set_upgrade_search_target", { enabled }),
  getForgeBases: () => invoke<ForgeBase[]>("get_forge_bases"),
  getForgePoe1Bases: () => invoke<ForgePoe1Base[]>("get_forge_poe1_bases"),
  getForgePoe1Affixes: (
    baseId: string,
    ilvl: number,
    influence: string | null,
  ) =>
    invoke<ForgePoe1Affixes>("get_forge_poe1_affixes", {
      baseId,
      ilvl,
      influence,
    }),
  /** `apercu` : calcul seul, sans l'ajouter à l'historique (Forge en direct). */
  planForgePoe1: (demande: ForgePoe1Request, apercu = false) =>
    invoke<ForgePoe1Result>("plan_forge_poe1", { demande, apercu }),
  analyzeForgePoe1Item: (texte: string) =>
    invoke<ForgePoe1StartItem>("analyze_forge_poe1_item", { texte }),
  getForgePoe1Prices: () => invoke<ForgePoe1Prices>("get_forge_poe1_prices"),
  proposeCraftPoe1: (slot: string, budget: number) =>
    invoke<CraftProposalPoe1>("propose_craft_poe1", { slot, budget }),
  proposeCraftCopied: (budget: number) => invoke<CraftProposal>("propose_craft_copied", { budget }),
  followProposedCraft: (demande: ForgePlanRequest) => invoke<void>("follow_proposed_craft", { demande }),
  proposeCraftCopiedPoe1: (budget: number) =>
    invoke<CraftProposalPoe1>("propose_craft_copied_poe1", { budget }),
  followProposedCraftPoe1: (demande: ForgePoe1Request) =>
    invoke<ForgePoe1History>("follow_proposed_craft_poe1", { demande }),
  getForgePoe1Advice: () =>
    invoke<ForgePoe1Tip | null>("get_forge_poe1_advice"),
  getForgePoe1History: () => invoke<ForgePoe1History>("get_forge_poe1_history"),
  deleteForgePoe1HistoryEntry: (id: number) =>
    invoke<ForgePoe1History>("delete_forge_poe1_history_entry", { id }),
  followForgePoe1Entry: (id: number | null) =>
    invoke<ForgePoe1History>("follow_forge_poe1_entry", { id }),
  openForgePoe1BuySearch: (demande: ForgePoe1Request) =>
    invoke<ForgeBuySearch>("open_forge_poe1_buy_search", { demande }),
  getForgeAffixes: (baseId: string, ilvl: number, rune: string | null = null) =>
    invoke<ForgeAffixes>("get_forge_affixes", { baseId, ilvl, rune }),
  analyzeForgeItem: (texte: string) =>
    invoke<ForgeStartItem>("analyze_forge_item", { texte }),
  openForgeBuySearch: (demande: ForgePlanRequest) =>
    invoke<ForgeBuySearch>("open_forge_buy_search", { demande }),
  getForgeCatalogue: () => invoke<ForgeCatalogueEntry[]>("get_forge_catalogue"),
  /** `apercu` : calcul seul, sans historique ni suivi par l'overlay (Forge en direct). */
  planForgeCraft: (demande: ForgePlanRequest, apercu = false) =>
    invoke<ForgePlanResult>("plan_forge_craft", { demande, apercu }),
  getForgeAdvice: () => invoke<ForgeTip | null>("get_forge_advice"),
  getForgeTracking: () => invoke<ForgeTracking | null>("get_forge_tracking"),
  stopForgeTracking: () => invoke<void>("stop_forge_tracking"),
  getForgeHistory: () => invoke<ForgeHistory>("get_forge_history"),
  deleteForgeHistoryEntry: (id: number) =>
    invoke<ForgeHistory>("delete_forge_history_entry", { id }),
  getForgePrices: () => invoke<ForgePrices>("get_forge_prices"),
  setForgePrices: (prix: Record<string, number>) =>
    invoke<ForgePrices>("set_forge_prices", { prix }),
  resetForgePrices: () => invoke<ForgePrices>("reset_forge_prices"),
  refreshForgePrices: (ligue: string | null) =>
    invoke<ForgePrices>("refresh_forge_prices", { ligue }),
  // Commandes du chantier Architecture / moteur, branchées dès leur fusion.
  evaluateItem: (item: ParsedItem) =>
    invoke<ItemDelta>("evaluate_item", { item }),
  openUpgradeSearch: (item: ParsedItem) =>
    invoke<UpgradeSearch>("open_upgrade_search", { item }),
  /** PoE 1, Alt+U : recherche pondérée par Path of Building pour l'objet copié. */
  openPoe1UpgradeSearch: () =>
    invoke<UpgradeSearch>("open_poe1_upgrade_search"),
  toggleCalculator: () => invoke<void>("toggle_calculator"),
  hideCalculator: () => invoke<void>("hide_calculator"),
  fitCalculator: (width: number, height: number) => invoke<void>("fit_calculator", { width, height }),
  setCalculatorKeyboard: (on: boolean) => invoke<boolean>("set_calculator_keyboard", { on }),
  getCalculatorRates: (refresh = false) => invoke<CalculatorRates>("get_calculator_rates", { refresh }),
  estimatePrice: (item: ParsedItem) =>
    invoke<PriceEstimate>("estimate_price", { item }),
  /** Cote trade (équipement de toute rareté), une fois par appui sur le raccourci du joueur. */
  tradePriceCheck: (item: ParsedItem, mods?: TradeModChoice[], anyBase?: boolean, edition?: Edition | null) =>
    invoke<TradePriceCheck>("trade_price_check", { item, mods: mods ?? null, anyBase: anyBase ?? false, edition: edition ?? null }),
  /** Éditeur de la cote : runes de la classe de l'objet et qualité modifiable. */
  getItemEditable: (item: ParsedItem) => invoke<Editable>("get_item_editable", { item }),
  /** Unique non identifié : uniques possibles pour sa base. */
  getPossibleUniques: (item: ParsedItem) => invoke<string[]>("get_possible_uniques", { item }),
  /** Unique non identifié vu comme l'unique choisi, pour le coter. */
  identifyUnique: (item: ParsedItem, name: string) => invoke<ParsedItem>("identify_unique", { item, name }),
  copyWhisper: (text: string) => invoke<void>("copy_whisper", { text }),
  openTradeListings: (url: string) =>
    invoke<void>("open_trade_listings", { url }),
};

export const on = {
  xpChanged: (cb: (s: XpStatus) => void): Promise<UnlistenFn> =>
    listen<XpStatus>(EVENTS.xpChanged, (e) => cb(e.payload)),
  /** Contrat : la charge est l'objet déjà parsé par le cœur Rust. */
  itemCopied: (cb: (p: ParsedItem) => void): Promise<UnlistenFn> =>
    listen<ParsedItem>(EVENTS.itemCopied, (e) => cb(e.payload)),
  zoneChanged: (cb: (p: ZoneChanged) => void): Promise<UnlistenFn> =>
    listen<ZoneChanged>(EVENTS.zoneChanged, (e) => cb(e.payload)),
  itemUnrecognized: (cb: (p: AppError) => void): Promise<UnlistenFn> =>
    listen<AppError>(EVENTS.itemUnrecognized, (e) => cb(e.payload)),
  overlayHidden: (cb: () => void): Promise<UnlistenFn> =>
    listen(EVENTS.overlayHidden, () => cb()),
  upgradeSearchRequested: (cb: () => void): Promise<UnlistenFn> =>
    listen(EVENTS.upgradeSearchRequested, () => cb()),
  priceCheckRequested: (cb: () => void): Promise<UnlistenFn> =>
    listen(EVENTS.priceCheckRequested, () => cb()),
  itemPriceCheck: (cb: (p: ParsedItem) => void): Promise<UnlistenFn> =>
    listen<ParsedItem>(EVENTS.itemPriceCheck, (e) => cb(e.payload)),
  updateAvailable: (cb: (p: UpdateInfo) => void): Promise<UnlistenFn> =>
    listen<UpdateInfo>(EVENTS.updateAvailable, (e) => cb(e.payload)),
  updateProgress: (cb: (p: UpdateProgress) => void): Promise<UnlistenFn> =>
    listen<UpdateProgress>(EVENTS.updateProgress, (e) => cb(e.payload)),
  updateCheckRequested: (cb: () => void): Promise<UnlistenFn> =>
    listen(EVENTS.updateCheckRequested, () => cb()),
  clientLogStatus: (cb: (p: ClientLogStatus) => void): Promise<UnlistenFn> =>
    listen<ClientLogStatus>(EVENTS.clientLogStatus, (e) => cb(e.payload)),
  languageChanged: (cb: (p: Langue) => void): Promise<UnlistenFn> =>
    listen<Langue>(EVENTS.languageChanged, (e) => cb(e.payload)),
  overlaySettings: (cb: (p: OverlaySettings) => void): Promise<UnlistenFn> =>
    listen<OverlaySettings>(EVENTS.overlaySettings, (e) => cb(e.payload)),
  measureSession: (cb: (p: MeasureStatus) => void): Promise<UnlistenFn> =>
    listen<MeasureStatus>(EVENTS.measureSession, (e) => cb(e.payload)),
  calculatorVisible: (cb: (visible: boolean) => void): Promise<UnlistenFn> =>
    listen<boolean>(EVENTS.calculatorVisible, (e) => cb(e.payload)),
  forgeTrackingChanged: (cb: (jeu: "poe1" | "poe2") => void): Promise<UnlistenFn> =>
    listen<"poe1" | "poe2">(EVENTS.forgeTrackingChanged, (e) => cb(e.payload)),
  calculatorKeyboard: (cb: (on: boolean) => void): Promise<UnlistenFn> =>
    listen<boolean>(EVENTS.calculatorKeyboard, (e) => cb(e.payload)),
  ledgerSession: (cb: (p: LedgerStatus) => void): Promise<UnlistenFn> =>
    listen<LedgerStatus>(EVENTS.ledgerSession, (e) => cb(e.payload)),
  characterChanged: (
    cb: (p: CharacterInfo | null) => void,
  ): Promise<UnlistenFn> =>
    listen<CharacterInfo | null>(EVENTS.characterChanged, (e) => cb(e.payload)),
  targetChanged: (cb: (p: CharacterInfo | null) => void): Promise<UnlistenFn> =>
    listen<CharacterInfo | null>(EVENTS.targetChanged, (e) => cb(e.payload)),
};

/**
 * Langue de l'interface de cette fenêtre : lue au démarrage puis suivie
 * quand le joueur la change dans Réglages. Hors Tauri : français.
 */
export function suivreLangue(): void {
  if (!isTauri()) return;
  void commands
    .getLanguage()
    .then(setLangue)
    .catch(() => undefined);
  void on.languageChanged(setLangue);
}
