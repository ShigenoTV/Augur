/**
 * Textes anglais de l'interface, indexés par la phrase française.
 * Les termes du jeu (mods, objets, monnaies, mécaniques) restent en anglais
 * des deux côtés. Le test `i18n.test.ts` vérifie que chaque `t("…")` du code
 * a sa traduction et que les `{variables}` correspondent.
 */
export const EN: Record<string, string> = {
  fermer: "close",
  réduire: "less",
  détails: "details",
  "Cherche des objets comparables sur le site de trade depuis ton PC":
    "Looks up comparable items on the trade site from your PC",
  coter: "price check",
  "Lance une recherche de trade pondérée depuis ton PC":
    "Runs a weighted trade search from your PC",
  chercher: "search",
  "chercher mieux": "find better",
  "Analyse de l'objet": "Analysing item",
  "Aucun personnage importé": "No character imported",
  "Importe ton personnage depuis la fenêtre Augur (code Path of Building) pour voir le gain de DPS et d'EHP.":
    "Import your character from the Augur window (Path of Building code) to see the DPS and EHP gain.",
  "Objet non reconnu": "Item not recognised",
  "Code\u00a0: {code}": "Code: {code}",
  "Copilot en pause": "Copilot paused",
  "comparé à": "compared with",
  "Comparaison en pause": "Comparison paused",
  "Le calcul du gain est coupé temporairement. Le prix reste disponible.":
    "Gain calculation is temporarily off. The price is still available.",
  "Masquer les {n} mods": "Hide the {n} mods",
  "Afficher les {n} mods": "Show the {n} mods",
  hausse: "up",
  baisse: "down",
  stable: "steady",
  confirmé: "confirmed",
  mesuré: "measured",
  supposé: "assumed",
  "et {n} autres": "and {n} more",
  "\u00a0: ": ": ",
  "{n}\u00a0pts": "{n} pts",
  "Archétype pas encore pris en charge.": "Archetype not supported yet.",
  "Ton archétype n'est pas encore pris en charge\u00a0: Augur préfère ne rien afficher plutôt qu'un chiffre faux. Le prix reste disponible.":
    "Your archetype is not supported yet: Augur would rather show nothing than a wrong number. The price is still available.",
  "Comparaison avec ton équipement": "Comparison with your gear",
  "DPS par exalt": "DPS per exalt",
  "set d'armes {n}": "weapon set {n}",
  remplace: "replaces",
  "DPS total": "Total DPS",
  "Spirit disponible": "Available Spirit",
  Alertes: "Warnings",
  "{res} sous le plafond ({after} / {cap})":
    "{res} below cap ({after} / {cap})",
  "Calcul approximatif": "Approximate calculation",
  "Mécaniques à confirmer": "Mechanics to confirm",
  Amélioration: "Upgrade",
  Régression: "Downgrade",
  Compromis: "Trade-off",
  Équivalent: "Sidegrade",
  Arme: "Weapon",
  "Arme secondaire": "Secondary weapon",
  "Main gauche": "Off hand",
  "Main gauche (set II)": "Off hand (set II)",
  Casque: "Helmet",
  Armure: "Body armour",
  Gants: "Gloves",
  Bottes: "Boots",
  Ceinture: "Belt",
  Amulette: "Amulet",
  "Anneau gauche": "Left ring",
  "Anneau droit": "Right ring",
  Flacon: "Flask",
  Charme: "Charm",
  "Résistance au feu": "Fire resistance",
  "Résistance au froid": "Cold resistance",
  "Résistance à la foudre": "Lightning resistance",
  "Résistance au chaos": "Chaos resistance",
  "Electrocute : seuil de buildup": "Electrocute: buildup threshold",
  "Shock : buildup": "Shock: buildup",
  "Ignite : buildup": "Ignite: buildup",
  "Freeze : buildup": "Freeze: buildup",
  "Heavy Stun": "Heavy Stun",
  "Set d'armes : bonus passifs du set": "Weapon set: set passive bonuses",
  "Réservation de Spirit": "Spirit reservation",
  "Ordre des opérations des dégâts": "Damage order of operations",
  "Certains mods de cet objet ne sont pas comptés":
    "Some mods on this item are not counted",
  "Certains mods de ton équipement ne sont pas comptés":
    "Some mods on your gear are not counted",
  "Certains passifs ne sont pas comptés": "Some passives are not counted",
  "Certains supports ne sont pas comptés": "Some supports are not counted",
  "Calcul générique : effets propres du sort non comptés":
    "Generic calculation: the spell's own effects are not counted",
  "Sort déclenché : cadence supposée": "Triggered spell: assumed rate",
  "Minions : DPS relatif (le % reste juste)":
    "Minions: relative DPS (the % is still right)",
  "Dégâts dans le temps : un seul effet actif supposé":
    "Damage over time: one active effect assumed",
  "Deux armes : critique moyen des deux mains":
    "Dual wielding: critical chance averaged over both hands",
  "Ailments (ignite, poison, saignement) : calcul moyen supposé":
    "Ailments (ignite, poison, bleeding): average calculation assumed",
  "Build fait sur une autre version de l'arbre":
    "Build made on another version of the tree",
  "EHP et résistances : vie, bouclier, armure (détail)":
    "EHP and resistances: life, shield, armour (details)",
  trade: "trade",
  "cote du marché": "market rate",
  estimation: "estimate",
  implicite: "implicit",
  rune: "rune",
  "enchant.": "enchant.",
  crafté: "crafted",
  fracturé: "fractured",
  désacralisé: "desecrated",
  "non identifié": "unidentified",
  Corrompu: "Corrupted",
  préfixe: "prefix",
  suffixe: "suffix",
  "Objet\u00a0: {nom}": "Item: {nom}",
  "Limite du site de trade atteinte\u00a0: reprise dans {duree}":
    "Trade site limit reached: resuming in {duree}",
  "{n} recherches en file, lancées dès que le site de trade le permet":
    "{n} searches queued, sent as soon as the trade site allows",
  "{n} recherche en file, lancée dès que le site de trade le permet":
    "{n} search queued, sent as soon as the trade site allows",
  "Prix désactivé temporairement.": "Price temporarily disabled.",
  "Pas de cote automatique : {touche} pour coter sur le trade.":
    "No automatic price: {touche} to price check on trade.",
  "Pas de cote automatique pour cet objet.":
    "No automatic price for this item.",
  "Prix indisponible pour l'instant.": "Price unavailable for now.",
  "{touche} pour coter sur le trade.": "{touche} to price check on trade.",
  "Recherche du prix en cours": "Looking up the price",
  Prix: "Price",
  "Prix de la pile ({n})": "Stack price ({n})",
  "{prix} l'unité": "{prix} each",
  "{n} annonces": "{n} listings",
  "{n} annonce": "{n} listing",
  Approximatif: "Approximate",
  "Certaines mécaniques de ce build ne sont pas encore modélisées.":
    "Some mechanics of this build are not modelled yet.",
  "Non supporté": "Not supported",
  "Augur ne sait pas encore calculer ce build : aucun chiffre n'est affiché.":
    "Augur can't calculate this build yet: no number is shown.",
  "{n}\u202fMo": "{n} MB",
  "Mise à jour disponible": "Update available",
  "Augur {version} est disponible": "Augur {version} is available",
  "tu as la {version}": "you have {version}",
  "canal bêta": "beta channel",
  "Masquer les nouveautés": "Hide what's new",
  Nouveautés: "What's new",
  "Plus tard": "Later",
  "Installer et redémarrer": "Install and restart",
  "Installation d'Augur {version}… Augur redémarre tout seul à la fin.":
    "Installing Augur {version}… Augur restarts by itself when done.",
  "sur {total}": "of {total}",
  "Installation…": "Installing…",
  "Vérification…": "Checking…",
  "Augur est à jour": "Augur is up to date",
  "Installer Augur {version} (tu as la {actuelle})":
    "Install Augur {version} (you have {actuelle})",
  "Installation d'Augur {version}…": "Installing Augur {version}…",
  "Rechercher une mise à jour": "Check for updates",
  "à l'instant": "just now",
  "il y a {n}\u202fmin": "{n} min ago",
  "il y a {n}\u202fh": "{n} h ago",
  "il y a {n}\u202fj": "{n} d ago",
  Jeu: "Game",
  "Ton personnage, ta cible et ce qui les sépare, les raccourcis en jeu et le dernier objet analysé.":
    "Your character, your target and what separates them, in-game shortcuts and the last item analysed.",
  "Décris l'objet voulu : le solveur cherche la suite de monnaies au coût moyen minimal, avec ses embranchements.":
    "Describe the item you want: the solver finds the currency sequence with the lowest average cost, with its branches.",
  "Suivi de tes sessions de farm de cartes et historique.":
    "Tracking of your map farming sessions and history.",
  Outils: "Tools",
  "Session de mesures et banc d'essai du parseur.":
    "Measuring session and parser test bench.",
  Réglages: "Settings",
  "Langue, journal du jeu, ligue souhaitée, raccourcis, mises à jour, diagnostic et signalement de bug.":
    "Language, game log, preferred league, shortcuts, updates, diagnostics and bug reporting.",
  "Le banc d'essai du parseur fonctionne dans l'application.":
    "The parser test bench works in the app.",
  Modules: "Modules",
  "Coûts affichés en": "Costs shown in",
  "Monnaie des coûts": "Cost currency",
  "Ouvre la Forge pour charger les prix": "Open Forge to load prices",
  "Jeu au premier plan": "Game in foreground",
  "Jeu non détecté": "Game not detected",
  "Données du jeu : {version}": "Game data: {version}",
  "Données du jeu indisponibles": "Game data unavailable",
  "Signaler un bug": "Report a bug",
  "Journal (dernières lignes) :": "Log (last lines):",
  "Proposer une idée": "Suggest an idea",
  "Décris l'objet voulu : Forge compare les méthodes de spam (Alteration, Chaos, Alchemy, Essences, Fossiles) par coût moyen.":
    "Describe the item you want: Forge compares spam methods (Alteration, Chaos, Alchemy, Essences, Fossils) by average cost.",
  "Personnage PoE 1 : où j'en suis": "PoE 1 character: where I am",
  "Personnage : où j'en suis": "Character: where I am",
  "Cible PoE 1 : où je vais": "PoE 1 target: where I'm going",
  "Cible : où je vais": "Target: where I'm going",
  "Écart actuel → cible": "Current gap → target",
  "Avec quoi faire monter cette ligne": "What would raise this line",
  "Calcul des pistes…": "Working out what would help…",
  "Pistes indisponibles pour le moment.": "Suggestions unavailable for now.",
  "Déjà au niveau de la cible.": "Already at the target's level.",
  "Aucun objet, support ou passif de la cible ne fait monter cette ligne à lui seul.":
    "No item, support or passive from the target raises this line on its own.",
  "Ce qui la fait le plus monter, essayé seul sur ton équipement actuel :":
    "What raises it most, each tried alone on your current gear:",
  "En PoE 1, seuls les objets sont chiffrés (Path of Building) : les gemmes et passifs qui manquent sont listés plus bas.":
    "In PoE 1, only items are calculated (Path of Building): missing gems and passives are listed below.",
  "{emplacement} de la cible : {objet}": "Target's {emplacement}: {objet}",
  "Support {support} sur {competence}": "{support} support on {competence}",
  "Passif de la cible : {stats}": "Target passive: {stats}",
  Raccourcis: "Shortcuts",
  "sur un objet en jeu : ouvre l'overlay avec sa cote poe.ninja":
    "on an item in game: opens the overlay with its poe.ninja price",
  "sur un objet en jeu : ouvre l'overlay":
    "on an item in game: opens the overlay",
  "sur l'objet en cours de craft : prochaine étape du plan Forge":
    "on the item being crafted: next step of the Forge plan",
  "ferme l'overlay (actif seulement quand il est affiché)":
    "closes the overlay (only active while it is shown)",
  "cherche un meilleur objet pour cet emplacement (ouvre le site de trade)":
    "looks for a better item for this slot (opens the trade site)",
  "Modifier les raccourcis": "Change shortcuts",
  "Le jeu doit être en mode « fenêtré sans bordure » pour que l'overlay s'affiche par-dessus.":
    'The game must be in "windowed fullscreen" (borderless) mode for the overlay to show on top.',
  "Dernier objet analysé": "Last item analysed",
  "Copié en jeu à {heure}": "Copied in game at {heure}",
  "Aucun objet depuis l'ouverture d'Augur : fais":
    "No item since Augur opened: press",
  "sur un objet en jeu, il s'affichera ici.":
    "on an item in game and it will show here.",
  "Session de mesures": "Measuring session",
  "Banc d'essai du parseur": "Parser test bench",
  "Colle ici le texte d'un objet copié en jeu (Ctrl+C).":
    "Paste the text of an item copied in game (Ctrl+C) here.",
  Analyser: "Analyse",
  "Langue de l'interface": "Interface language",
  "Journal du jeu (Client.txt)": "Game log (Client.txt)",
  "Ligue souhaitée": "Preferred league",
  "Recherche d'upgrades (Alt+U)": "Upgrade search (Alt+U)",
  "Raccourcis de l'overlay": "Overlay shortcuts",
  "Affichage de l'overlay": "Overlay display",
  "Mises à jour": "Updates",
  "Vérification automatique au démarrage puis toutes les 6 heures.":
    "Checked automatically at startup, then every 6 hours.",
  "Rejoindre la bêta": "Join the beta",
  "Les mises à jour sont signées et vérifiées avant installation. Rien ne s'installe sans ton accord.":
    "Updates are signed and verified before installing. Nothing is installed without your consent.",
  Diagnostic: "Diagnostics",
  "Rechercher des mises à jour": "Check for updates",
  "Change les textes d'Augur (fenêtre, overlay, bandeau). Les noms de mods, d'objets et de monnaies restent en anglais, comme dans le jeu.":
    "Changes Augur's text (window, overlay, banner). Mod, item and currency names stay in English, as in the game.",
  "Réglage non enregistré": "Setting not saved",
  "Ligue PoE 1 enregistrée.": "PoE 1 league saved.",
  "Ligue enregistrée. Actualise les prix dans la Forge pour charger son relevé.":
    "League saved. Refresh prices in Forge to load its price list.",
  "Ligue de PoE 1 : elle servira aux prix et à la recherche sur le site de trade.":
    "PoE 1 league: used for prices and for searches on the trade site.",
  "Les prix des devises et de la Forge sont relevés pour cette ligue.":
    "Currency and Forge prices are taken for this league.",
  "(par défaut)": "(default)",
  "Liste des ligues indisponible : liste réduite, réessaie plus tard.":
    "League list unavailable: short list, try again later.",
  "Ligue non enregistrée": "League not saved",
  exalts: "exalts",
  chaos: "chaos",
  divines: "divines",
  "Alt+U cherchera l'objet de ta cible.":
    "Alt+U will search for your target's item.",
  "Alt+U cherchera mieux que ton objet.":
    "Alt+U will search for better than your item.",
  "Indique un nombre entier de {devise}, ou laisse vide pour chercher sans limite.":
    "Enter a whole number of {devise}, or leave empty to search without a limit.",
  "Budget enregistré : {n} {devise} au plus.":
    "Budget saved: {n} {devise} at most.",
  "Recherche sans limite de prix.": "Search without a price limit.",
  "Prix maximum des objets proposés par la recherche d'upgrades (sur le site de trade, dans la ligue souhaitée).":
    "Maximum price of items offered by the upgrade search (on the trade site, in the preferred league).",
  "sans limite": "no limit",
  "Budget en {devise}": "Budget in {devise}",
  "Devise du budget": "Budget currency",
  Enregistrer: "Save",
  "Ce que cherche le raccourci de recherche (Alt+U par défaut) :":
    "What the search shortcut (Alt+U by default) looks for:",
  "Mode de la recherche d'upgrades": "Upgrade search mode",
  "Mieux que mon objet": "Better than my item",
  "L'objet de ma cible": "My target's item",
  "« L'objet de ma cible » cherche l'objet du personnage cible pour l'emplacement de l'objet copié (l'unique, ou ses mods à 80 % de leur valeur). Sans objet cible à cet emplacement, Alt+U cherche mieux que ton objet.":
    "\"My target's item\" searches for the target character's item in the copied item's slot (the unique, or its mods at 80% of their value). With no target item in that slot, Alt+U searches for better than your item.",
  "Fermer l'overlay": "Close the overlay",
  "Chercher un meilleur objet (recherche de trade pondérée)":
    "Find a better item (weighted trade search)",
  "Coter l'objet survolé, sans Ctrl+C (cote seule)": "Price check the hovered item, no Ctrl+C needed",
  "Ouvrir l'overlay sur un objet": "Open the overlay on an item",
  "fixé par le jeu": "set by the game",
  "Prochaine étape du plan Forge": "Next step of the Forge plan",
  "Tape la combinaison…": "Press the key combination…",
  Annuler: "Cancel",
  Modifier: "Change",
  "Ces touches ne sont prises au jeu que pendant l'affichage de l'overlay. Ajoute Ctrl ou Alt à une lettre (Échap et F1 à F12 peuvent rester seuls).":
    "These keys are only taken from the game while the overlay is shown. Add Ctrl or Alt to a letter (Esc and F1 to F12 can be used alone).",
  "Raccourcis par défaut": "Default shortcuts",
  "Raccourci refusé": "Shortcut rejected",
  "Overlay compact": "Compact overlay",
  "Verdict, gain principal, prix et alertes seulement. Le bouton « détails » de l'overlay déplie le reste pour l'objet affiché.":
    'Verdict, main gain, price and warnings only. The overlay\'s "details" button expands the rest for the item shown.',
  "Épingler l'overlay": "Pin the overlay",
  "Il reste ouvert quand le curseur s'éloigne et garde sa place : glisse son bord du haut pour le déplacer. Les objets copiés suivants s'y affichent. {touche} le ferme. Aussi réglable depuis l'overlay (bouton « épingler »).":
    'It stays open when the cursor moves away and keeps its place: drag its top edge to move it. Items copied next show in it. {touche} closes it. Also available from the overlay ("pin" button).',
  "Bandeau Atlas Ledger en jeu": "Atlas Ledger banner in game",
  "Pendant une session Atlas Ledger, une ligne fine en haut de l'écran affiche la durée, les maps, le gain et le gain par heure. Les clics la traversent : elle ne gêne pas le jeu. Le gain vient des relevés de coffres faits pendant la session (PoE 1, automatiques toutes les 10 minutes par défaut, réglables dans la carte des coffres) ; sans relevé, le bandeau montre le rythme en maps par heure.":
    "During an Atlas Ledger session, a thin line at the top of the screen shows the duration, maps, profit and profit per hour. Clicks pass through it: it doesn't get in the way of the game. Profit comes from stash snapshots taken during the session (PoE 1, automatic every 10 minutes by default, adjustable in the stash card); without snapshots, the banner shows the pace in maps per hour.",
  Taille: "Size",
  "Taille d'origine": "Original size",
  Échap: "Esc",
  Maj: "Shift",
  "Client.txt\u00a0: recherche…": "Client.txt: searching…",
  "Client.txt introuvable": "Client.txt not found",
  "Indique son emplacement ci-dessous, ou passe le jeu au premier plan : Augur le retrouve à partir du jeu lancé.":
    "Enter its location below, or bring the game to the foreground: Augur finds it from the running game.",
  "Zone\u00a0: {zone}": "Zone: {zone}",
  "Client.txt trouvé": "Client.txt found",
  "La zone s'affichera au prochain changement de zone en jeu.":
    "The zone will show at the next zone change in game.",
  "{n}\u00a0objet": "{n} item",
  "{n}\u00a0objets": "{n} items",
  "{n}\u00a0code PoB": "{n} PoB code",
  "{n}\u00a0codes PoB": "{n} PoB codes",
  "{n}\u00a0zone": "{n}⍽zone",
  "{n}\u00a0zones": "{n}⍽zones",
  "{n}\u00a0note": "{n}⍽note",
  "{n}\u00a0notes": "{n}⍽notes",
  "Aucune compétence active dans le build": "No active skill in the build",
  ", qualité {q} %": ", quality {q}%",
  "Compétence comparée : {nom} niveau {niveau}":
    "Compared skill: {nom} level {niveau}",
  "Compétence principale : {nom} niveau {niveau}":
    "Main skill: {nom} level {niveau}",
  "Fichier suivi\u00a0:": "File watched:",
  "Augur n'a pas encore trouvé Client.txt.":
    "Augur hasn't found Client.txt yet.",
  "Dossier du jeu, ex. {exemple}": "Game folder, e.g. {exemple}",
  "Utiliser ce chemin": "Use this path",
  "Détection automatique": "Automatic detection",
  "Tu peux coller le dossier du jeu, son dossier « logs » ou le chemin complet de Client.txt.":
    'You can paste the game folder, its "logs" folder or the full path to Client.txt.',
  "Chemin refusé": "Path rejected",
  "Emplacements essayés ({n})": "Locations tried ({n})",
  "La session de mesures fonctionne dans l'application.":
    "The measuring session works in the app.",
  "Enregistrement depuis {heure}\u00a0: {contenu}":
    "Recording since {heure}: {contenu}",
  "Note libre : DPS du panneau de compétence, résistances, contexte du relevé…":
    "Free note: DPS from the skill panel, resistances, context of the reading…",
  "Ajouter la note": "Add note",
  "Arrêter et exporter": "Stop and export",
  "Pendant la session, Augur garde chaque objet copié en jeu (Ctrl+C et Ctrl+Alt+C), les codes Path of Building que tu copies et les zones lues dans Client.txt. Les panneaux du jeu ne sont pas lisibles : note leurs valeurs dans le champ prévu.":
    "During the session, Augur keeps every item copied in game (Ctrl+C and Ctrl+Alt+C), the Path of Building codes you copy and the zones read from Client.txt. The game's panels can't be read: note their values in the field provided.",
  "Démarrer une session de mesures": "Start a measuring session",
  "Dernier export ({contenu})\u00a0:": "Last export ({contenu}):",
  "Copier dans le presse-papier": "Copy to clipboard",
  "Copié.": "Copied.",
  "Rien n'est envoyé : les fichiers restent dans Documents\\Augur\\mesures. Aussi accessible depuis l'icône Augur de la barre des tâches.":
    "Nothing is sent: the files stay in Documents\\Augur\\mesures. Also available from the Augur icon in the taskbar.",
  "L'import fonctionne dans l'application.": "Import works in the app.",
  "{classe} niveau {niveau}": "{classe} level {niveau}",
  "Supports : {liste}": "Supports: {liste}",
  "DPS calculé sur": "DPS calculated on",
  "Automatique (compétence principale du build)": "Automatic (build's main skill)",
  "{nom} niveau {niveau} (groupe {groupe})": "{nom} level {niveau} (group {groupe})",
  "{nom} niveau {niveau}": "{nom} level {niveau}",
  "DPS de {competence}": "{competence} DPS",
  "Compétence introuvable dans le build.": "Skill not found in the build.",
  "Aucun personnage PoE 2 importé.": "No PoE 2 character imported.",
  "{objets} objets équipés, {passifs} passifs":
    "{objets} items equipped, {passifs} passives",
  "PoE 1 : Path of Building tourne dans Augur. Ctrl+C sur un objet en jeu dit s'il est mieux que le tien (DPS, EHP, vie, résistances).":
    "PoE 1: Path of Building runs inside Augur. Ctrl+C on an item in game tells you whether it beats yours (DPS, EHP, life, resistances).",
  "Augur ne calcule que les compétences qui infligent des dégâts (sorts, attaques, minions) : le gain de DPS ne sera pas affiché pour cette compétence.":
    "Augur only calculates skills that deal damage (spells, attacks, minions): the DPS gain won't be shown for this skill.",
  Changer: "Change",
  Oublier: "Forget",
  "Le build que tu vises (le tien plus tard, ou celui d'un guide). Augur te montre l'écart avec ton personnage actuel et, en jeu, si un objet copié t'en rapproche.":
    "The build you're aiming for (yours later, or one from a guide). Augur shows you the gap with your current character and, in game, whether a copied item brings you closer.",
  "Dans Path of Building {jeu} : Import/Export Build > Generate > Copy, puis colle le code ici. Sur pobb.in, utilise le bouton de copie du code (pas le lien).":
    "In Path of Building {jeu}: Import/Export Build > Generate > Copy, then paste the code here. On pobb.in, use the copy-code button (not the link).",
  "Code Path of Building (eNrt…)": "Path of Building code (eNrt…)",
  Importer: "Import",
  "Import refusé": "Import rejected",
  "Troisième anneau": "Third ring",
  "Flacon {n}": "Flask {n}",
  "Charme {n}": "Charm {n}",
  Joyau: "Jewel",
  Atteint: "Reached",
  "Unique à obtenir : {nom}": "Unique to get: {nom}",
  "Rien d'équipé, unique à obtenir : {nom}":
    "Nothing equipped, unique to get: {nom}",
  "Rien d'équipé": "Nothing equipped",
  "{n} mod manquant": "{n} missing mod",
  "{n} mods manquants": "{n} missing mods",
  "{n} plus faible": "{n} weaker",
  "{n} plus faibles": "{n} weaker",
  "Importe ton personnage actuel et un personnage cible (le build que tu vises) : Augur te montrera ce qui les sépare, emplacement par emplacement.":
    "Import your current character and a target character (the build you're aiming for): Augur will show you what separates them, slot by slot.",
  "La cible est un autre personnage ({cible}, toi : {toi}) : l'arbre de passifs ne se compare pas vraiment.":
    "The target is a different character ({cible}, you: {toi}): the passive trees don't really compare.",
  "Chiffres de Path of Building, tels qu'exportés avec chaque code. Un « — » : réexporte le code depuis Path of Building.":
    'Numbers from Path of Building, as exported with each code. A "—": re-export the code from Path of Building.',
  "Chiffres calculés par Augur, comme l'overlay (cible sans résistance, mana plein).":
    "Numbers calculated by Augur, like the overlay (target without resistances, full mana).",
  "Approximatif : une partie des builds n'est pas encore traduite.":
    "Approximate: part of the builds isn't translated yet.",
  "Compétences différentes ({a} / {b}) : les DPS ne se comparent pas vraiment.":
    "Different skills ({a} / {b}): the DPS don't really compare.",
  "Équipement : {n} emplacement atteint sur {total}":
    "Gear: {n} slot reached out of {total}",
  "Équipement : {n} emplacements atteints sur {total}":
    "Gear: {n} slots reached out of {total}",
  détail: "details",
  "Actuel : {actuel} · Cible : {cible}": "Current: {actuel} · Target: {cible}",
  rien: "nothing",
  "Manque : {mod}": "Missing: {mod}",
  "Plus faible : {actuel} (cible {cible})": "Weaker: {actuel} (target {cible})",
  Gemmes: "Gems",
  "Toutes les gemmes de la cible sont là.":
    "All of the target's gems are there.",
  "Compétence manquante : {nom}": "Missing skill: {nom}",
  "{competence} : support {support} manquant":
    "{competence}: missing support {support}",
  Passifs: "Passives",
  "Arbre identique à la cible.": "Tree identical to the target.",
  "{n} à prendre": "{n} to take",
  "{n} à retirer": "{n} to remove",
  "{actuel} passifs alloués, {cible} dans la cible":
    "{actuel} passives allocated, {cible} in the target",
  Vie: "Life",
  "Bouclier d'énergie": "Energy shield",
  Actuel: "Current",
  Cible: "Target",
  Écart: "Gap",
  "Donne un titre court au bug.": "Give the bug a short title.",
  "Décris ce que tu as fait.": "Describe what you did.",
  "Décris ce qui s'est passé.": "Describe what happened.",
  "Ticket ouvert dans ton navigateur. Le texte était trop long et a été raccourci : complète-le avant de cliquer sur « Create ».":
    'Ticket opened in your browser. The text was too long and has been shortened: complete it before clicking "Create".',
  "Ticket ouvert dans ton navigateur : relis-le, ajoute une capture si besoin, puis clique sur « Create ».":
    'Ticket opened in your browser: read it over, add a screenshot if needed, then click "Create".',
  "Ticket ouvert dans ton navigateur. Le texte était trop long et a été raccourci. Le rapport complet est aussi dans ton presse-papiers : si une case est vide ou raccourcie (ou si GitHub n'affiche qu'une description vide), colle-le avec Ctrl+V, puis clique sur « Create ».":
    'Ticket opened in your browser. The text was too long and has been shortened. The full report is also on your clipboard: if a field is empty or shortened (or if GitHub only shows an empty description), paste it with Ctrl+V, then click "Create".',
  "Ticket ouvert dans ton navigateur. Le rapport complet est aussi dans ton presse-papiers : si une case est vide ou raccourcie (ou si GitHub n'affiche qu'une description vide), colle-le avec Ctrl+V, puis clique sur « Create ».":
    'Ticket opened in your browser. The full report is also on your clipboard: if a field is empty or shortened (or if GitHub only shows an empty description), paste it with Ctrl+V, then click "Create".',
  "Donne un titre court à ton idée.": "Give your idea a short title.",
  "Décris ton idée.": "Describe your idea.",
  "Ticket ouvert dans ton navigateur : relis-le, puis clique sur « Create ». Ton idée est aussi dans le presse-papiers si une case est vide (Ctrl+V).":
    'Ticket opened in your browser: read it over, then click "Create". Your idea is also on your clipboard if a field is empty (Ctrl+V).',
  "Ticket ouvert dans ton navigateur : relis-le, puis clique sur « Create ».":
    'Ticket opened in your browser: read it over, then click "Create".',
  "Installation ou SmartScreen / antivirus":
    "Installation or SmartScreen / antivirus",
  "Overlay (Ctrl+C sur un objet)": "Overlay (Ctrl+C on an item)",
  "Objet mal lu ou « Objet non reconnu »":
    'Item misread or "Item not recognised"',
  "Personnage (import Path of Building)": "Character (Path of Building import)",
  Forge: "Forge",
  "Atlas Ledger": "Atlas Ledger",
  Historique: "History",
  Autre: "Other",
  "Prix et recherche sur le trade": "Prices and trade search",
  "Outils (session de mesures, banc d'essai)":
    "Tools (measuring session, test bench)",
  "Nouvelle fonction": "New feature",
  "La copie du diagnostic fonctionne dans l'application.":
    "Copying the diagnostics works in the app.",
  "Diagnostic copié : colle-le dans un ticket ou un message à Max.":
    "Diagnostics copied: paste them into a ticket or a message to Max.",
  "Diagnostic disponible dans l'application.":
    "Diagnostics available in the app.",
  "Journal d'Augur ({n} lignes, la plus récente en bas)":
    "Augur log ({n} lines, most recent at the bottom)",
  "Journal de diagnostic": "Diagnostic log",
  "Rien d'anormal depuis le démarrage.": "Nothing unusual since startup.",
  "Copier le diagnostic": "Copy diagnostics",
  Actualiser: "Refresh",
  "Aucune donnée personnelle : ton dossier Windows est masqué (~) et le nom de ton personnage n'apparaît pas. Rien n'est envoyé par Augur.":
    "No personal data: your Windows folder is masked (~) and your character's name doesn't appear. Augur sends nothing.",
  "Le signalement fonctionne dans l'application.":
    "Bug reporting works in the app.",
  "Titre court": "Short title",
  "L'overlay reste vide sur un anneau": "The overlay stays empty on a ring",
  "Où est le problème ?": "Where is the problem?",
  "Ce que tu as fait": "What you did",
  "1. Ctrl+C sur un anneau rare\n2. …": "1. Ctrl+C on a rare ring\n2. …",
  "Ce que tu attendais, et ce qui s'est passé":
    "What you expected, and what happened",
  "Texte de l'objet (facultatif, Ctrl+C en jeu puis colle ici)":
    "Item text (optional, Ctrl+C in game then paste here)",
  "Joindre le diagnostic ci-dessous": "Attach the diagnostics below",
  "Préparer le ticket": "Prepare the ticket",
  "Augur ouvre un ticket GitHub prérempli dans ton navigateur (compte GitHub gratuit nécessaire). Rien n'est envoyé tant que tu n'as pas cliqué sur « Create ». Le ticket est public : n'y mets aucune information personnelle.":
    'Augur opens a pre-filled GitHub ticket in your browser (free GitHub account needed). Nothing is sent until you click "Create". The ticket is public: don\'t put any personal information in it.',
  "La proposition d'idée fonctionne dans l'application.":
    "Suggesting an idea works in the app.",
  "Afficher le prix dans l'overlay compact":
    "Show the price in the compact overlay",
  "Quelle partie d'Augur ?": "Which part of Augur?",
  "Ton idée": "Your idea",
  "Pourquoi ce serait utile (facultatif)": "Why it would be useful (optional)",
  "Augur ouvre un ticket GitHub prérempli dans ton navigateur (compte GitHub gratuit nécessaire). Rien n'est envoyé tant que tu n'as pas cliqué sur « Create ». Le ticket est public.":
    'Augur opens a pre-filled GitHub ticket in your browser (free GitHub account needed). Nothing is sent until you click "Create". The ticket is public.',
  "tablettes : {liste}": "tablets: {liste}",
  "Sans étiquette": "No label",
  "Mécaniques ciblées": "Targeted mechanics",
  "Tablettes de précurseur": "Precursor tablets",
  "Séparées par des virgules": "Comma-separated",
  Note: "Note",
  "Atlas, build, contexte…": "Atlas, build, context…",
  "Enregistrer l'étiquette": "Save label",
  "Enregistrée.": "Saved.",
  "Atlas Ledger fonctionne dans l'application.":
    "Atlas Ledger works in the app.",
  "Session depuis {heure}": "Session since {heure}",
  "zone actuelle : {zone}": "current zone: {zone}",
  Rythme: "Pace",
  "Durée moyenne d'une map": "Average map duration",
  "Temps en map / hideout / ville": "Time in map / hideout / town",
  Niveau: "Level",
  Durée: "Duration",
  Entrées: "Entries",
  "Arrêter et enregistrer": "Stop and save",
  "Pendant la session, Augur lit Client.txt pour compter les maps, le temps passé dans chacune et ton rythme en maps par heure. Étiquette ta stratégie pour comparer tes sessions.":
    "During the session, Augur reads Client.txt to count maps, the time spent in each one and your pace in maps per hour. Label your strategy to compare your sessions.",
  "Démarrer une session de farm": "Start a farming session",
  Début: "Start",
  Stratégie: "Strategy",
  Moyenne: "Average",
  Étiqueter: "Label",
  Confirmer: "Confirm",
  Supprimer: "Delete",
  "Valeur du butin : à venir, l'API des réserves n'est pas ouverte pour PoE 2. Rien n'est envoyé : l'historique reste sur ce PC.":
    "Loot value: coming later, the stash API isn't open for PoE 2. Nothing is sent: the history stays on this PC.",
  "Augur n'est ni affilié à Grinding Gear Games ni approuvé par eux.":
    "This product isn't affiliated with or endorsed by Grinding Gear Games in any way.",
  Connecter: "Connect",
  Compte: "Account",
  "Avec mon budget": "With my budget",
  "ex. 200": "e.g. 200",
  Budget: "Budget",
  "de chance de finir le craft en suivant le plan":
    "chance of finishing the craft by following the plan",
  "Saisis un montant positif.": "Enter a positive amount.",
  "Saisis ce que tu peux dépenser pour voir ta chance de finir.":
    "Enter what you can spend to see your chance of finishing.",
  "Prix relevés il y a {age} : le coût moyen peut avoir changé.":
    "Prices taken {age} ago: the average cost may have changed.",
  "Actualisation…": "Refreshing…",
  progrès: "progress",
  recul: "setback",
  "retours en arrière": "backward steps",
  Dézoomer: "Zoom out",
  "Taille réelle": "Actual size",
  Zoomer: "Zoom in",
  Ajuster: "Fit",
  "Faire tenir tout l'arbre dans la zone": "Fit the whole tree in view",
  "Faire tenir tout le plan dans la zone": "Fit the whole plan in view",
  "Afficher le plan sur toute la fenêtre": "Show the plan across the whole window",
  "Plein écran": "Full screen",
  "Quitter le plein écran": "Exit full screen",
  "Quitter le plein écran (Échap)": "Exit full screen (Esc)",
  "Afficher l'arbre sur toute la fenêtre": "Show the tree across the whole window",
  "Glisse pour te déplacer, Ctrl + molette pour zoomer.": "Drag to pan, Ctrl + mouse wheel to zoom.",
  "Objectif atteint": "Goal reached",
  "{n} fois par craft en moyenne": "{n} times per craft on average",
  "Abandonner l'objet": "Abandon the item",
  reste: "remaining",
  "{n} résultat(s) plus rare(s) non dessiné(s)":
    "{n} rarer outcome(s) not drawn",
  "Chaque case est un état de l'objet et la monnaie à utiliser ; « reste » est le coût espéré pour finir depuis cet état. Les résultats les plus rares sont regroupés (+N) ; survole une case pour l'état complet.":
    'Each box is a state of the item and the currency to use; "remaining" is the expected cost to finish from that state. The rarest outcomes are grouped (+N); hover a box for the full state.',
  Préfixes: "Prefixes",
  Suffixes: "Suffixes",
  Normal: "Normal",
  Magique: "Magic",
  Rare: "Rare",
  vierge: "blank",
  "tier trop bas : {mod}": "tier too low: {mod}",
  "{n} mauvais préfixe": "{n} bad prefix",
  "{n} mauvais préfixes": "{n} bad prefixes",
  "{n} mauvais suffixe": "{n} bad suffix",
  "{n} mauvais suffixes": "{n} bad suffixes",
  "{n} jours": "{n} days",
  "moins de 1 %": "less than 1%",
  "plus de 99 %": "more than 99%",
  "1 sur {n}": "1 in {n}",
  "(niv. {n})": "(lvl {n})",
  "aucun mod voulu": "no wanted mod",
  "{n} autre préfixe": "{n} other prefix",
  "{n} autres préfixes": "{n} other prefixes",
  "{n} autre suffixe": "{n} other suffix",
  "{n} autres suffixes": "{n} other suffixes",
  "metamod « {nom} »": 'metamod "{nom}"',
  "un autre mod": "another mod",
  "fracturé : {mods}": "fractured: {mods}",
  ou: "or",
  "{n} situations, surtout {etat}": "{n} situations, mostly {etat}",
  "Objet fini": "Finished item",
  "Divine Orb (affichage en Divine)": "Divine Orb (display in Divine)",
  "Posé seulement par une Essence ou un Alloy":
    "Only added by an Essence or an Alloy",
  "Tier minimum": "Minimum tier",
  "tout tier": "any tier",
  "Nature du mod": "Mod type",
  "Nature du mod sur l'objet fini : fracturé (Fracturing Orb ou marquage), désacralisé (os abyssal) ou posé par une Essence":
    "Mod type on the finished item: fractured (Fracturing Orb or marking), desecrated (abyssal bone) or added by an Essence",
  "peu importe": "any",
  "par Essence": "by Essence",
  "à fracturer": "to fracture",
  "pas encore désacralisé": "not desecrated yet",
  "pas encore par Essence": "not by Essence yet",
  "T{n} ou mieux": "T{n} or better",
  "Mod de liche : posé seulement par un os abyssal (Désécration). Poids non mesurés : coût approximatif.":
    "Lich mod: only added by an abyssal bone (Desecration). Weights not measured: approximate cost.",
  "Mod « Conquerors » : posé seulement par un Bloodvial (Bloodmark puis Reforge, mod fracturé). Poids non mesurés : coût approximatif.":
    "“Conquerors” mod: only added by a Bloodvial (Bloodmark then Reforge, fractured mod). Weights not measured: approximate cost.",
  "Incompatible avec « {mod} », déjà coché : même groupe d'exclusion, un objet ne peut pas porter les deux.":
    "Incompatible with “{mod}”, already ticked: same exclusion group, an item cannot carry both.",
  "Affixes voulus incompatibles": "Incompatible wanted affixes",
  "« {a} » et « {b} » s'excluent (même groupe d'exclusion) : décoche l'un des deux.":
    "“{a}” and “{b}” exclude each other (same exclusion group): untick one of them.",
  "Rune d'influence": "Influence rune",
  aucune: "none",
  "Rune d'Expedition sertie dans l'objet : ses mods d'influence s'ajoutent à ceux de la base. Elle reste sur l'objet, chaque base neuve en demande une.":
    "Expedition rune socketed in the item: its influence mods are added to the base's. It stays on the item, so each new base needs another one.",
  Désécré: "Desecrated",
  Fossile: "Fossil",
  Voilé: "Veiled",
  Toutes: "All",
  "Famille de mods": "Mod family",
  "Aucun mod de cette famille de ce côté.": "No mod of this family on this side.",
  "Chance d'être le prochain mod de ce côté (parmi les mods de cette famille)":
    "Chance to be the next mod on this side (among mods of this family)",
  "Mod de la base : tiré au hasard par les monnaies de craft":
    "Base mod: rolled at random by crafting currencies",
  "Mod Breach : posé seulement par un Altered Collarbone (Désécration d'un bijou)":
    "Breach mod: only added by an Altered Collarbone (desecrating a jewellery item)",
  "Mod d'influence : tiré seulement sur un objet de cette influence":
    "Influence mod: only rolls on an item with this influence",
  "Mod de fossile : tiré ou forcé seulement par un fossile":
    "Fossil mod: only rolled or forced by a fossil",
  "Mod voilé : obtenu seulement en dévoilant un mod voilé (monnaie voilée)":
    "Veiled mod: only obtained by unveiling a veiled mod (veiled currency)",
  "Chance d'être le prochain mod de ce côté":
    "Chance of being the next mod on this side",
  Os: "Bone",
  "Objet de départ (objet existant)": "Starting item (existing item)",
  "Objet de départ (base neuve)": "Starting item (fresh base)",
  "Colle le texte d'un objet déjà en ta possession (Ctrl+Alt+C en jeu) pour que le plan reparte de là où tu en es, au lieu d'une base neuve. Laisse vide pour repartir d'une base neuve, comme avant.":
    "Paste the text of an item you already own (Ctrl+Alt+C in game) so the plan starts from where you are, instead of a fresh base. Leave empty to start from a fresh base, as before.",
  "niveau {n}": "level {n}",
  "{n} mod(s)": "{n} mod(s)",
  Préfixe: "Prefix",
  P: "P",
  S: "S",
  Suffixe: "Suffix",
  "(fracturé)": "(fractured)",
  "non reconnu : compté comme un mauvais mod":
    "not recognised: counted as a bad mod",
  "sans probabilité connue : compté comme un mauvais mod":
    "no known probability: counted as a bad mod",
  "Repartir d'une base neuve": "Start again from a fresh base",
  "Colle ici le texte de l'objet…": "Paste the item text here…",
  "Analyse…": "Analysing…",
  corrigé: "edited",
  "Prix de {nom} en Exalted": "Price of {nom} in Exalted",
  "Ligue des prix": "Price league",
  "changer dans Réglages": "change in Settings",
  "Prix actualisés.": "Prices refreshed.",
  "Actualiser les prix": "Refresh prices",
  "Relevé {ligue} du {date}": "{ligue} prices from {date}",
  "sans cote : {n}": "unpriced: {n}",
  "Aucun relevé : valeurs indicatives de septembre 2026.":
    "No price list: indicative values from September 2026.",
  "Essences et Alloys ({n}/{total} avec un prix)":
    "Essences and Alloys ({n}/{total} with a price)",
  "Prix enregistrés.": "Prices saved.",
  "Enregistrer mes prix": "Save my prices",
  "Corrections oubliées.": "Edits cleared.",
  "Oublier mes corrections ({n})": "Clear my edits ({n})",
  "Prix en Exalted Orbs. Ta saisie l'emporte sur la cote du marché, qui l'emporte sur les valeurs indicatives. La base neuve et sa revente n'ont pas de cote : saisis-les. Une Essence ou un Alloy sans prix n'est pas proposé dans les plans.":
    "Prices in Exalted Orbs. Your input wins over the market price, which wins over indicative values. The fresh base and its resale have no price: enter them. An Essence or Alloy without a price isn't used in plans.",
  "Aucun plan calculé pour l'instant : chaque calcul s'ajoute ici.":
    "No plan calculated yet: each calculation is added here.",
  Base: "Base",
  "Affixes voulus": "Wanted affixes",
  "Coût espéré": "Expected cost",
  "Calculé le": "Calculated on",
  suivi: "tracked",
  "Calculé depuis un objet déjà en possession":
    "Calculated from an item you already own",
  "objet existant": "existing item",
  Rouvrir: "Reopen",
  "Supprimer le plan {nom}": "Delete the {nom} plan",
  "Rouvrir recalcule le plan aux prix du moment. Le plan suivi par l'overlay est gardé quand tu fermes Augur.":
    "Reopen recalculates the plan at current prices. The plan tracked by the overlay is kept when you close Augur.",
  "Crafter : environ {montant} d'économie en moyenne":
    "Craft: about {montant} saved on average",
  "Acheter : environ {montant} d'économie en moyenne":
    "Buy: about {montant} saved on average",
  "Équivalent : l'écart est trop faible pour trancher":
    "Even: the difference is too small to call",
  "Crafter ou acheter ?": "Craft or buy?",
  "Chercher l'objet à l'achat": "Look for the item to buy",
  "Prix d'achat estimé": "Estimated purchase price",
  "ex. 150": "e.g. 150",
  "Recherche ouverte dans ton navigateur ({n} filtre(s), même base, du moins cher au plus cher). Reporte le prix d'un objet qui te convient.":
    "Search opened in your browser ({n} filter(s), same base, cheapest first). Enter the price of an item that suits you.",
  "Non filtré : {liste} (vérifie-le sur l'annonce).":
    "Not filtered: {liste} (check it on the listing).",
  "Saisis un prix positif.": "Enter a positive price.",
  "Craft : {craft} en moyenne depuis ton objet · achat : {achat}.":
    "Craft: {craft} on average from your item · buy: {achat}.",
  "Craft : {craft} en moyenne, base neuve comprise · achat : {achat}.":
    "Craft: {craft} on average, fresh base included · buy: {achat}.",
  "Le craft revient moins cher que l'achat dans {p} des crafts simulés.":
    "Crafting is cheaper than buying in {p} of simulated crafts.",
  "Estimation : le coût du craft dépend des prix de l'onglet Prix, le prix d'achat de ta recherche.":
    "Estimate: the craft cost depends on the prices in the Prices tab, the purchase price on your search.",
  "Arbre de décision": "Decision tree",
  Étapes: "Steps",
  "Liste de courses": "Shopping list",
  "Coût moyen": "Average cost",
  "depuis ton objet": "from your item",
  "base neuve comprise ({montant})": "fresh base included ({montant})",
  "Une fois sur deux": "Half the time",
  "médiane de {n} crafts simulés": "median of {n} simulated crafts",
  "Budget sûr (9 sur 10)": "Safe budget (9 in 10)",
  "99 sur 100 : {montant}": "99 in 100: {montant}",
  Abandons: "Abandons",
  "{n} étapes en moyenne": "{n} steps on average",
  "Actualiser relance le calcul aux prix du jour.":
    "Refresh reruns the calculation at today's prices.",
  "Budget depuis ton objet, d'après les crafts simulés et les prix de l'onglet Prix.":
    "Budget from your item, based on simulated crafts and the prices in the Prices tab.",
  "Budget base neuve comprise ({montant}), d'après les crafts simulés et les prix de l'onglet Prix.":
    "Budget including the fresh base ({montant}), based on simulated crafts and the prices in the Prices tab.",
  "Coût approximatif": "Approximate cost",
  "Coût très approximatif": "Very approximate cost",
  "Aucun poids mesuré pour cette classe d'objet : tous les mods ont le même poids dans le calcul.":
    "No measured weights for this item class: every mod has the same weight in the calculation.",
  "Aucun poids mesuré pour cette classe d'objet : tous les mods ont le même poids, les probabilités et les coûts sont très approximatifs.":
    "No measured weights for this item class: every mod has the same weight, so chances and costs are very approximate.",
  "{n} mod(s) déplacés à la 1.0 reprennent leur poids d'avant la 1.0 (estimation).":
    "{n} mod(s) moved in 1.0 reuse their pre-1.0 weight (estimate).",
  "{n} mod(s) de cette base n'ont pas de poids connu et sont écartés du calcul : le coût réel peut différer.":
    "{n} mod(s) on this base have no known weight and are left out of the calculation: the real cost may differ.",
  Objet: "Item",
  Action: "Action",
  "Coût espéré pour finir depuis cet état":
    "Expected cost to finish from this state",
  Reste: "Remaining",
  "~{n} essais": "~{n} tries",
  "À acheter (en moyenne)": "To buy (on average)",
  Quantité: "Quantity",
  Coût: "Cost",
  "Calcul : {n} états, {ms} ms": "Calculation: {n} states, {ms} ms",
  "vérifié sur {n} crafts simulés (moyenne {montant})":
    "checked on {n} simulated crafts (average {montant})",
  "Corrige les prix dans l'onglet Prix.":
    "Correct the prices in the Prices tab.",
  "Forge fonctionne dans l'application.": "Forge works in the app.",
  "Essences et Alloys (avec un prix)": "Essences and Alloys (with a price)",
  "Plan de craft": "Craft plan",
  "Historique ({n})": "History ({n})",
  "L'overlay suit le plan": "The overlay is tracking the plan",
  "(niv. {n} : {mods}).": "(lvl {n}: {mods}).",
  "En jeu, Ctrl+Alt+C sur l'objet en cours de craft affiche la prochaine étape.":
    "In game, Ctrl+Alt+C on the item being crafted shows the next step.",
  "Arrêter le suivi": "Stop tracking",
  "Type d'objet": "Item type",
  "Choisir…": "Choose…",
  "Rechercher l'objet": "Search item",
  "ex. cuffs, sceptre…": "e.g. cuffs, sceptre…",
  "Aucun objet trouvé": "No item found",
  "Niveau d'objet": "Item level",
  "{n} bases avec des poids connus": "{n} bases with known weights",
  "{n} mod(s) éligibles sans poids connu : ils sont écartés, les probabilités sont approximatives.":
    "{n} eligible mod(s) without a known weight: they are left out, probabilities are approximate.",
  "Monnaies autorisées ({n}/{total})": "Allowed currencies ({n}/{total})",
  "Calcul en cours…": "Calculating…",
  "Calculer le plan": "Calculate the plan",
  "Coche les affixes voulus (3 préfixes et 3 suffixes au plus).":
    "Tick the wanted affixes (3 prefixes and 3 suffixes at most).",
  "{n} affixe(s) voulu(s), depuis ton objet.":
    "{n} wanted affix(es), from your item.",
  "{n} affixe(s) voulu(s), depuis une base neuve.":
    "{n} wanted affix(es), from a fresh base.",
  "Calcul impossible": "Calculation failed",
  "Prix utilisés (cote du marché, ligue {ligue})":
    "Prices used (market rate, {ligue} league)",
  "Prix utilisés (cote en cours de chargement)": "Prices used (rates loading)",
  "Cote incomplète : {erreur}": "Incomplete rates: {erreur}",
  Monnaie: "Currency",
  Cote: "Rate",
  "Ton prix (Chaos)": "Your price (Chaos)",
  auto: "auto",
  "Prix de {nom}": "Price of {nom}",
  "Pas à pas : quoi faire selon l'objet obtenu":
    "Step by step: what to do depending on the item you get",
  "Objet {rarete} : ": "{rarete} item: ",
  "dans les autres cas.": "in other cases.",
  si: "if",
  "et {n} autre(s) cas": "and {n} other case(s)",
  "Où en est ton objet ?": "Where is your item at?",
  Rareté: "Rarity",
  absent: "missing",
  présent: "present",
  "tier trop bas": "tier too low",
  "Autres préfixes": "Other prefixes",
  "Autres suffixes": "Other suffixes",
  aucun: "none",
  "À faire :": "To do:",
  "(reste environ {montant} en moyenne)":
    "(about {montant} remaining on average)",
  "Le plan ne passe presque jamais par cette situation : vérifie l'objet, ou repars d'un objet Normal.":
    "The plan almost never goes through this situation: check the item, or start again from a Normal item.",
  "Plan conseillé (Exalted, Annulment, metamods) : jusqu'à {n} mods voulus pour l'instant.":
    "Recommended plan (Exalted, Annulment, metamods): up to {n} wanted mods for now.",
  "Pas de plan conseillé : des prix manquent, ou l'objet est hors d'atteinte.":
    "No recommended plan: some prices are missing, or the item is out of reach.",
  "Plan conseillé depuis ton objet : environ":
    "Recommended plan from your item: about",
  "Plan conseillé : environ": "Recommended plan: about",
  "en moyenne": "on average",
  "{n} fois moins que le meilleur spam": "{n} times less than the best spam",
  "Sur ton objet, commence par :": "On your item, start with:",
  "Commence par :": "Start with:",
  "Ensuite, à chaque étape, la meilleure action selon l'objet obtenu.":
    "Then, at each step, the best action depending on the item you get.",
  "hors prix de la base": "excluding the base price",
  "Budget depuis ton objet, d'après les crafts simulés et les prix utilisés.":
    "Budget from your item, based on simulated crafts and the prices used.",
  "Budget hors prix de la base, d'après les crafts simulés et les prix utilisés.":
    "Budget excluding the base price, based on simulated crafts and the prices used.",
  "Nombre moyen": "Average count",
  "Actions écartées faute de prix : {liste}.":
    "Actions left out for lack of a price: {liste}.",
  "Un prix a changé depuis le calcul : relance « Comparer les méthodes ».":
    'A price changed since the calculation: run "Compare methods" again.',
  "Actualiser relance le calcul à la cote du jour.":
    "Refresh reruns the calculation at today's rates.",
  "Aucune méthode de spam ne mène à cet objet":
    "No spam method leads to this item",
  "Essaie un tier plus bas, moins d'affixes, ou un niveau d'objet plus haut.":
    "Try a lower tier, fewer affixes, or a higher item level.",
  "Méthode la moins chère :": "Cheapest method:",
  environ: "about",
  "{n} essais": "{n} tries",
  Méthode: "Method",
  "Chance par essai": "Chance per try",
  "Coût d'un essai": "Cost per try",
  "Essais pour réussir une fois sur deux, puis neuf fois sur dix":
    "Tries to succeed half the time, then nine times in ten",
  "Essais (médian / 9 sur 10)": "Tries (median / 9 in 10)",
  "Craft final : {monnaies}": "Final craft: {monnaies}",
  "({montant}, payé une fois)": "({montant}, paid once)",
  "prix inconnu": "unknown price",
  "Coûts hors prix de la base. Le coût moyen suppose qu'on recommence jusqu'à réussir, plus le craft d'établi final s'il y en a un ; un essai sur deux finit avant le nombre médian. Les crafts d'établi doivent être débloqués.":
    "Costs exclude the base price. The average cost assumes you keep going until you succeed, plus the final bench craft if there is one; half of the attempts finish before the median count. Bench crafts must be unlocked.",
  "Cette base n'est plus dans les données de la Forge PoE 1.":
    "This base is no longer in the PoE 1 Forge data.",
  "mod {n}": "mod {n}",
  Influence: "Influence",
  Aucune: "None",
  "Objet à double influence (par exemple après un Awakener's Orb) : les mods des deux influences peuvent sortir.":
    "Item with two influences (for example after an Awakener's Orb): mods from both influences can roll.",
  "Seconde influence": "Second influence",
  "Implicites Eldritch déjà posés sur l'objet : les monnaies Eldritch ne touchent que les préfixes (Exarch dominant) ou les suffixes (Eater dominant). Pas d'implicites Eldritch sur un objet influencé.":
    "Eldritch implicits already on the item: Eldritch currencies only touch prefixes (Exarch dominant) or suffixes (Eater dominant). No Eldritch implicits on an influenced item.",
  "Implicites Eldritch": "Eldritch implicits",
  Aucun: "None",
  "Exarch dominant (préfixes)": "Exarch dominant (prefixes)",
  "Le plan part d'une base sans influence : les mods {inf} ne sortent qu'après le {orbe}, qui pose l'influence et un mod {inf} sur un objet Rare.":
    "The plan starts from a base without influence: {inf} modifiers only appear after the {orbe}, which adds the influence and one {inf} modifier to a Rare item.",
  "Base sans influence (influence posée par le {orbe})":
    "Base without influence (influence added by the {orbe})",
  "Eater dominant (suffixes)": "Eater dominant (suffixes)",
  "Implicite : {liste}": "Implicit: {liste}",
  "Metamod d'établi sur l'objet : {nom}.": "Bench metamod on the item: {nom}.",
  "Objet fracturé : le mod fracturé reste quoi qu'on fasse, le plan ne le retire jamais.":
    "Fractured item: the fractured mod stays whatever you do, the plan never removes it.",
  "Posé seulement par une Essence, un fossile ou un dévoilement (monnaie voilée)":
    "Only added by an Essence, a fossil or an unveil (veiled currency)",
  "Comparer les méthodes": "Compare methods",
  "Décoche les affixes voulus, retire l'objet de départ et efface le résultat":
    "Unticks the wanted affixes, removes the starting item and clears the result",
  Réinitialiser: "Reset",
  "Actualiser la cote": "Refresh rates",
  "{n} affixe(s) voulu(s) : {liste}.": "{n} wanted affix(es): {liste}.",
  "Historique et suivi en jeu": "History and in-game tracking",
  "Craft : {craft} en moyenne (hors prix de la base) · achat : {achat}.":
    "Craft: {craft} on average (excluding the base price) · buy: {achat}.",
  "Chaque plan calculé arrive ici. Le dernier est suivi par l'overlay : Ctrl+Alt+C sur ton objet en cours de craft donne l'action à faire.":
    "Each calculated plan lands here. The latest is tracked by the overlay: Ctrl+Alt+C on your item being crafted gives the action to take.",
  "L'overlay suit": "The overlay is tracking",
  "({mods}) : Ctrl+Alt+C sur l'objet en cours de craft.":
    "({mods}): Ctrl+Alt+C on the item being crafted.",
  "Aucun plan suivi par l'overlay.": "No plan tracked by the overlay.",
  "niv. {n}": "lvl {n}",
  Suivre: "Track",
  "Épinglé : l'overlay reste ouvert et à sa place. Glisse le bord du haut pour le déplacer.":
    "Pinned: the overlay stays open and in place. Drag the top edge to move it.",
  "Épingler : l'overlay reste ouvert quand le curseur s'éloigne":
    "Pin: the overlay stays open when the cursor moves away",
  épinglé: "pinned",
  épingler: "pin",
  "Préparation de la recherche de l'objet cible…":
    "Preparing the search for the target item…",
  "Recherche de {nom} ouverte dans ton navigateur.":
    "Search for {nom} opened in your browser.",
  "Recherche de l'objet cible ouverte dans ton navigateur : {mods}{ignores}.":
    "Search for the target item opened in your browser: {mods}{ignores}.",
  "{n} mod": "{n} mod",
  "{n} mods": "{n} mods",
  "{n} non cherché": "{n} not searched",
  "{n} non cherchés": "{n} not searched",
  "Path of Building pèse les stats de cet emplacement…":
    "Path of Building is weighing the stats for this slot…",
  "Recherche d'upgrades ouverte dans ton navigateur : {stats}":
    "Upgrade search opened in your browser: {stats}",
  "Recherche de l'objet ouverte dans ton navigateur.":
    "Item search opened in your browser.",
  "Préparation de la recherche…": "Preparing the search…",
  "Recherche ouverte dans ton navigateur : {stats}":
    "Search opened in your browser: {stats}",
  "Recherche ouverte dans ton navigateur (défense seule) : {stats}":
    "Search opened in your browser (defence only): {stats}",
  "Aucune annonce comparable en ligne.": "No comparable listing online.",
  "Annonces les moins chères": "Cheapest listings",
  Vendeurs: "Sellers",
  Vendeur: "Seller",
  "Comme le menu du site de trade. Changeable aussi dans l'overlay, à côté des mods cherchés.":
    "Same as the trade site menu. Can also be changed in the overlay, next to the searched mods.",
  "Niv.": "iLvl",
  Qualité: "Quality",
  "En ligne": "Listed",
  "Implicites et runes": "Implicits and runes",
  "Pour vendre vite : {prix}": "To sell fast: {prix}",
  "(juste sous les annonces les moins chères)": "(just under the cheapest listings)",
  Vente: "Sale",
  "En personne": "In person",
  "En ligne depuis plus de 24 h : souvent oubliée par son vendeur.": "Listed more than 24 h ago: often forgotten by its seller.",
  "Clic : copier le message à envoyer au vendeur": "Click: copy the message to send to the seller",
  "{n} annonce en personne de plus de 24 h écartée du prix.": "{n} in-person listing older than 24 h left out of the price.",
  "{n} annonces en personne de plus de 24 h écartées du prix.": "{n} in-person listings older than 24 h left out of the price.",
  "Message copié : colle-le dans le chat du jeu (Entrée, Ctrl+V).": "Message copied: paste it in the game chat (Enter, Ctrl+V).",
  "Une cote est déjà en cours : rappuie dans un instant.": "A price check is already running: press again in a moment.",
  "Mods cherchés : {n} sur {total}": "Searched mods: {n} of {total}",
  "Le site de trade ne sait pas chercher ce mod": "The trade site cannot search this mod",
  "Valeur demandée au trade (molette ou − / +)": "Value asked on trade (wheel or − / +)",
  "Cote en cours…": "Price check running…",
  "Relancer la cote avec ces mods ({raccourci})": "Price check again with these mods ({raccourci})",
  "Ouvrir la recherche sur le trade ↗": "Open the search on the trade site ↗",
  "Ouvre dans le navigateur la recherche de la dernière cote": "Opens the last price check's search in the browser",
  "Aucun mod coché : seule la base sera cotée.": "No mod checked: only the base will be priced.",
  "Aucune annonce comparable en ligne : décoche des mods, baisse leur valeur ou cherche toutes les bases.":
    "No comparable listing online: uncheck mods, lower their values or search every base.",
  "Chercher toutes les bases de la catégorie, pas seulement celle de l'objet":
    "Search every base of the category, not only this item's",
  "Toutes les bases (pas seulement {base})": "Every base (not only {base})",
  "Objet normal : cote de la base seule, à prendre comme un ordre d'idée.":
    "Normal item: base-only price, a rough idea at best.",
  "recherche élargie : au moins {min} mods sur {total}": "wider search: at least {min} of {total} mods",
  "recherche élargie : au moins {min} mods sur {total}, toutes les bases":
    "wider search: at least {min} of {total} mods, any base",
  "DPS de l'arme": "Weapon DPS",
  "DPS": "DPS",
  "Physique": "Physical",
  "Élémentaire": "Elemental",
  "Chaos": "Chaos",
  "Résistances totales": "Total resistance",
  "Cote trade (Ctrl+D)": "Trade price check (Ctrl+D)",
  "Réglage de la cote enregistré.": "Price check setting saved.",
  "Indique une marge entière de 1 à {max} %.": "Enter a whole margin from 1 to {max}%.",
  "Ligue privée": "Private league",
  "Laisse vide pour coter dans la ligue souhaitée. Sinon, son nom exact tel que sur le site de trade.": "Leave empty to price in the preferred league. Otherwise, its exact name as on the trade site.",
  "Nom de compte": "Account name",
  "Tes propres annonces sont écartées du prix estimé.": "Your own listings are left out of the estimated price.",
  "Valeur des mods cherchés": "Searched mod values",
  "Marge des mods cherchés, en pour cent": "Searched mod margin, in percent",
  "Valeur exacte": "Exact value",
  "Ctrl+D cherche chaque mod à au moins cette part de sa valeur (−20 % par défaut). Ajustable ensuite mod par mod dans l'overlay.": "Ctrl+D searches each mod at no less than this share of its value (−20% by default). You can still adjust each mod in the overlay.",
  "Devise des prix": "Price currency",
  "Au-delà d'une divine, le prix reste affiché en divines.": "Above one divine, prices are still shown in divines.",
  "Glisser pour déplacer l'overlay épinglé": "Drag to move the pinned overlay",
  "Glisser pour déplacer l'overlay (il reste à cette place)": "Drag to move the overlay (it stays there)",
  "Mesures en cours : objet enregistré": "Measuring: item recorded",
  "{n} annonce comparable en ligne : voir sur le trade":
    "{n} comparable listing online: see on trade",
  "{n} annonces comparables en ligne : voir sur le trade":
    "{n} comparable listings online: see on trade",
  "{n} mod non cherché": "{n} mod not searched",
  "{n} mods non cherchés": "{n} mods not searched",
  Unique: "Unique",
  Devise: "Currency",
  Gemme: "Gem",
  "Carte de divination": "Divination card",
  "{min} à {max} c": "{min} to {max} c",
  "Lecture de l'objet…": "Reading the item…",
  "Objet non lu": "Item not read",
  "chercher mieux sur le trade": "find better on trade",
  "Comparaison avec ton build…": "Comparing with your build…",
  "Importe ton code Path of Building (page Copilot) pour savoir si cet objet est mieux que le tien.":
    "Import your Path of Building code (Copilot page) to find out whether this item beats yours.",
  "Comparaison impossible : {erreur}": "Comparison failed: {erreur}",
  "Détail du calcul": "Calculation details",
  "À la place de {nom} ({emplacement}) : DPS":
    "Instead of {nom} ({emplacement}): DPS",
  inchangé: "unchanged",
  "niveau d'objet {n}": "item level {n}",
  "{n} liens": "{n} links",
  corrompu: "corrupted",
  "Cote approximative en {ligue}": "Approximate price in {ligue}",
  "Pas de cote.": "No price.",
  "Recherche de trade : {liste}.": "Trade search: {liste}.",
  "Plan suivi depuis la fenêtre Augur": "Plan tracked from the Augur window",
  "Objet non suivi": "Item not tracked",
  "(non reconnu : compté comme mauvais mod)":
    "(not recognised: counted as a bad mod)",
  "(mod sans probabilité connue : compté comme mauvais mod)":
    "(mod with no known probability: counted as a bad mod)",
  "Tous les affixes voulus sont sur l'objet. Plus rien à dépenser.":
    "All wanted affixes are on the item. Nothing more to spend.",
  "Prochaine étape": "Next step",
  "Objet à revendre ou à jeter": "Item to sell or discard",
  "{montant} par essai": "{montant} per try",
  "~{n} essais attendus": "~{n} tries expected",
  "reste {reste} (plan entier : {total})":
    "{reste} remaining (whole plan: {total})",
  "Résultats possibles du prochain essai :":
    "Possible outcomes of the next try:",
  "Pas d'étape": "No step",
  "Le plan ne prévoit rien dans cet état.":
    "The plan has nothing for this state.",
  "Niveau d'objet {objet} sous celui du plan ({plan}) : des paliers manquent, refais le plan.":
    "Item level {objet} below the plan's ({plan}): some tiers are missing, redo the plan.",
  "{n} mod(s) voulu(s) sur {total}": "{n} wanted mod(s) out of {total}",
  "Objet fini : tous les mods voulus sont là.":
    "Item finished: all wanted mods are there.",
  "Action conseillée": "Recommended action",
  "{montant} par utilisation": "{montant} per use",
  "environ {montant} restant en moyenne":
    "about {montant} remaining on average",
  "Pas de plan conseillé : il manque des prix (onglet Forge).":
    "No recommended plan: some prices are missing (Forge tab).",
  "{n} essai": "{n} try",
  "~{montant} dépensés": "~{montant} spent",
  "~{montant} dépensé": "~{montant} spent",
  "Ça a marché : objet fini": "It worked: item finished",
  "Ça a marché, reste {montant}": "It worked, {montant} remaining",
  "avant : {montant}": "before: {montant}",
  "Raté, reste {montant}": "Missed, {montant} remaining",
  "Même objet qu'à la copie précédente": "Same item as the previous copy",
  "Chercher l'objet de la cible": "Search for the target's item",
  "C'est l'unique de ta cible ({slot}) : {nom}":
    "This is your target's unique ({slot}): {nom}",
  "Ta cible porte {nom} ({slot})": "Your target wears {nom} ({slot})",
  "un unique": "a unique",
  "Vers la cible ({slot}) : {n} mod sur {total}":
    "Towards the target ({slot}): {n} mod out of {total}",
  "Vers la cible ({slot}) : {n} mods sur {total}":
    "Towards the target ({slot}): {n} mods out of {total}",
  "ton objet : {n} sur {total}": "your item: {n} out of {total}",
  "manque {mod}": "missing {mod}",
  "faible : {actuel} (cible {cible})": "weak: {actuel} (target {cible})",
  "… et {n} autre": "… and {n} more",
  "… et {n} autres": "… and {n} more",
  Session: "Session",
  Maps: "Maps",
  Gain: "Profit",
  "Craft proposé selon budget":
    "Suggested craft for a budget",
  "Craft proposé selon budget, sans cible":
    "Suggested craft for a budget, without a target",
  "Importe ton personnage : Augur proposera des crafts pour ses objets, sans personnage cible.":
    "Import your character: Augur will suggest crafts for its items, without a target character.",
  "Sans personnage cible : Augur essaie les mods de la base de l'objet porté, garde ceux qui rapportent le plus de DPS et d'EHP, et donne la chance de finir le craft dans ton budget.":
    "Without a target character: Augur tries the mods of the equipped item's base, keeps those that bring the most DPS and EHP, and gives the chance to finish the craft within your budget.",
  "Augur part de l'objet porté et cherche les crafts qui le rapprochent de l'objet de la cible, avec la chance de finir dans ton budget et le gain de DPS et d'EHP.":
    "Augur starts from the equipped item and looks for crafts that bring it closer to the target's item, with the chance to finish within your budget and the DPS and EHP gain.",
  "Emplacement":
    "Slot",
  "Calcul…":
    "Calculating…",
  "Proposer":
    "Suggest",
  "Ou acheter":
    "Or buy",
  "Un plan de Forge par candidat : quelques secondes.":
    "One Forge plan per candidate: a few seconds.",
  "Un plan de Forge par candidat, puis chaque objet essayé par Path of Building : quelques secondes.":
    "One Forge plan per candidate, then each item tried in Path of Building: a few seconds.",
  "Path of Building n'a pas pu essayer certains objets : leur gain est compté nul.":
    "Path of Building couldn't try some items: their gain counts as zero.",
  "Crafts proposés selon budget":
    "Suggested crafts for a budget",
  "Plan suivi : fais l'étape, puis recopie l'objet (Ctrl+Alt+C) pour la suivante.":
    "Plan tracked: do the step, then copy the item again (Ctrl+Alt+C) for the next one.",
  "Suivre : {etape}":
    "Track: {etape}",
  "Plan suivi dans la Forge : copie l'objet en jeu (Ctrl+Alt+C) et l'overlay donne l'étape suivante.":
    "Plan tracked in the Forge: copy the item in game (Ctrl+Alt+C) and the overlay gives the next step.",
  "Depuis {objet} ({base}, niveau d'objet {ilvl}), budget {budget}.":
    "From {objet} ({base}, item level {ilvl}), budget {budget}.",
  "Aucun craft n'a une chance sur deux de finir avec ce budget.":
    "No craft has an even chance of finishing within this budget.",
  "Le moins cher demande environ {cout}.":
    "The cheapest needs about {cout}.",
  "{actuel} → {minimum} ou mieux":
    "{actuel} → {minimum} or better",
  "Ajouter {minimum} ou mieux":
    "Add {minimum} or better",
  "Coût moyen {cout}":
    "Average cost {cout}",
  "{chance} de finir dans le budget":
    "{chance} chance to finish within budget",
  "Gain {gain}":
    "Gain {gain}",
  "Première étape : {etape}":
    "First step: {etape}",
  "Le plan peut retirer des mods de l'objet ou repartir d'une base neuve s'il rate.":
    "If it fails, the plan may remove mods from the item or restart from a fresh base.",
  "Suivre dans la Forge":
    "Track in the Forge",
  "Déjà atteints (gardés par le plan) : {mods}":
    "Already reached (kept by the plan): {mods}",
  "Impossibles sur cette base : {mods}":
    "Not possible on this base: {mods}",
  "Lignes de l'objet non reconnues, comptées comme des mods sans intérêt : {mods}":
    "Unrecognised item lines, counted as useless mods: {mods}",
  "Niveau d'objet absent de l'export : {ilvl} supposé.":
    "Item level missing from the export: {ilvl} assumed.",
  "Augur ne calcule pas le DPS de cette compétence : seul l'EHP compte.":
    "Augur doesn't calculate this skill's DPS: only EHP counts.",
  "Gain approximatif : une partie du build n'est pas encore traduite.":
    "Approximate gain: part of the build isn't translated yet.",
  "Memory Strands de la base : les monnaies qui relancent des mods ne tirent que les meilleurs tiers, et en consomment au passage. Un objet de départ qui en affiche les remplace. Calcul plus long avec des Strands.":
    "Base Memory Strands: currencies that reroll mods only roll the best tiers, and use some up along the way. A starting item that shows some replaces them. Slower calculation with Strands.",
  "Memory Strands":
    "Memory Strands",
  "{n}+ Memory Strands":
    "{n}+ Memory Strands",
  "palier {n}":
    "tier {n}",
  "établi":
    "crafting bench",
  "fracturé, ne se retire pas":
    "fractured, can't be removed",
  "Augur retire un à un les mods de chaque objet rare porté et recalcule le DPS et l'EHP. Le premier mod de la liste est celui qui coûte le moins à perdre : c'est lui à reforger.":
    "Augur removes the mods of each equipped rare item one at a time and recalculates DPS and EHP. The first mod in the list costs the least to lose: that's the one to reforge.",
  "Recalculer":
    "Recalculate",
  "Classer les mods":
    "Rank the mods",
  "Path of Building recalcule le personnage sans chaque mod : quelques secondes.":
    "Path of Building recalculates the character without each mod: a few seconds.",
  "Aucun objet rare non corrompu avec au moins deux mods n'est porté.":
    "No uncorrupted rare item with at least two mods is equipped.",
  "Masquer":
    "Hide",
  "À reforger : {mod}":
    "To reforge: {mod}",
  "DPS {p}":
    "DPS {p}",
  "EHP {p}":
    "EHP {p}",
  "Reforger dans la Forge":
    "Reforge in Forge",
  "DPS non calculé pour cette compétence : seul l'EHP compte.":
    "DPS not calculated for this skill: only EHP counts.",
  "Approximatif : des lignes de l'objet ou du personnage ne sont pas toutes comprises.":
    "Approximate: some lines of the item or character aren't understood.",
  "Quel mod reforger ?":
    "Which mod to reforge?",
  "au feu": "fire",
  "au froid": "cold",
  "à la foudre": "lightning",
  "au chaos": "chaos",
  "{flux} : la résistance {depuis} devient résistance {vers}":
    "{flux}: the {depuis} resistance becomes {vers} resistance",
  "Dernière étape": "Last step",
  "{montant}, une seule fois": "{montant}, once",
  "Dernière étape : un Flux": "Last step: a Flux",
  "Conseil : le mod à fracturer": "Tip: which mod to fracture",
  "Finitions": "Finishing steps",
  "Serle's Triumph serti dans la châsse d'Augment : un 4e suffixe permis. Son prix est compté une fois.": "Serle's Triumph socketed in the Augment socket: a 4th suffix is allowed. Its price is counted once.",
  "Serle's Triumph (+1 suffixe)": "Serle's Triumph (+1 suffix)",
  "Whetstones jusqu'à 20 %, puis Vaal Blacksmith's Infuser jusqu'à 30 % (risque de corruption). Affiché à part, hors coût espéré.": "Whetstones up to 20%, then Vaal Blacksmith's Infuser up to 30% (corruption risk). Shown separately, not in the expected cost.",
  "Qualité jusqu'à 30 %": "Quality up to 30%",
  "Vaal Orb en tout dernier pour une châsse de plus (l'objet est corrompu). Affiché à part, hors coût espéré.": "Vaal Orb at the very end for one more socket (the item is corrupted). Shown separately, not in the expected cost.",
  "Châsse en plus (Vaal Orb)": "Extra socket (Vaal Orb)",
  "Nombre minimum de châsses de la base cherchée par « Acheter la base » (une base Exceptional en a une de plus). Vide : peu importe.": "Minimum number of sockets of the base searched by “Buy the base” (an Exceptional base has one more). Empty: any.",
  "Châsses min.": "Min. sockets",
  "Châsses minimum de la base": "Minimum sockets of the base",
  "Ouvre le site de trade sur cette base neuve, niveau d'objet {n} ou plus (sans atteindre le niveau qui ajoute des mods au pool), dans la ligue des Réglages.": "Opens the trade site on this new base, item level {n} or more (below the level that adds mods to the pool), in the league from Settings.",
  "compris dans le coût": "included in the cost",
  "hors coût espéré": "not in the expected cost",
  "Fracture plutôt « {conseille} » (niveau {niveauConseille}) que « {fracture} » (niveau {niveauFracture}) : l'Omen of Whittling retire toujours le mod du plus bas niveau, il ne touchera jamais au mod de niveau {niveauFracture}.":
    "Fracture “{conseille}” (level {niveauConseille}) rather than “{fracture}” (level {niveauFracture}): Omen of Whittling always removes the lowest level modifier, so it will never touch the level {niveauFracture} modifier.",
  "{etape}. Le plan crafte d'abord le mod sous l'autre élément ; le Flux ({montant}) est compris dans les coûts.":
    "{etape}. The plan first crafts the mod with the other element; the Flux ({montant}) is included in the costs.",
  "Objet du plan obtenu": "Plan item obtained",
  "Flux au hasard": "Random Flux",
  "Une autre résistance que ce Flux sait convertir est sur l'objet : il convertira l'une des deux au hasard.":
    "Another resistance this Flux can convert is on the item: it will convert one of the two at random.",
  "Commandes de chat": "Chat commands",
  "Une touche envoie une commande dans le chat du jeu (une seule par appui). « @last » au début ou à la fin vise le dernier joueur en message privé. Aucune touche n'est attribuée par défaut.":
    "A key sends one command to the game chat (one per press). “@last” at the start or end targets the last player you whispered with. No key is assigned by default.",
  Commande: "Command",
  "sans touche": "no key",
  Touche: "Key",
  "Sans touche": "Remove key",
  Envoyer: "Send",
  "Retirer la commande": "Remove the command",
  "Ajouter une commande": "Add a command",
  "Commandes par défaut": "Default commands",
  "Commandes enregistrées.": "Commands saved.",
  "Commandes non enregistrées": "Commands not saved",
  "Les touches ne sont prises que lorsque le jeu est au premier plan. « Envoyer » décoché : le texte reste dans le chat, à compléter.":
    "Keys are only taken while the game is in the foreground. With “Send” unticked, the text stays in the chat for you to finish.",
  "{n} mod à éviter": "{n} mod to avoid",
  "{n} mods à éviter": "{n} mods to avoid",
  "{n} mod gênant": "{n} annoying mod",
  "{n} mods gênants": "{n} annoying mods",
  "Aucun mod à éviter": "No mod to avoid",
  "{n} voulu": "{n} wanted",
  "{n} voulus": "{n} wanted",
  Profil: "Profile",
  "Aucun mod sur cette Waystone.": "No mod on this Waystone.",
  "Aucun mod sur cette carte.": "No mod on this map.",
  "Carte non identifiée : mods inconnus.": "Unidentified map: mods unknown.",
  "Clic sur un mod : à éviter, gênant, voulu, puis sans marque.": "Click a mod: avoid, annoying, wanted, then unmarked.",
  "Éditer l'objet avant la cote": "Edit the item before pricing",
  "Qualité du catalyseur": "Catalyst quality",
  Retirer: "Remove",
  "Fermer la liste des runes": "Close the rune list",
  "Ajouter une rune, un Soul Core ou une Idol": "Add a Rune, Soul Core or Idol",
  "La cote est relancée avec l'objet modifié (une recherche).": "Pricing runs again with the edited item (one search).",
  "Uniques possibles sur {base} :": "Possible uniques on {base}:",
  "Clic sur un unique : sa cote, comme s'il était identifié.": "Click a unique: its price, as if identified.",
  "Limite du trade : encore {n} recherche permise sur {s} s": "Trade limit: {n} more search allowed in {s} s",
  "Limite du trade : encore {n} recherches permises sur {s} s": "Trade limit: {n} more searches allowed in {s} s",
  "7 jours : {v} %": "7 days: {v}%",
  "Suivi d'XP": "XP tracker",
  "Personnage": "Character",
  "Niveau −1": "Level −1",
  "Niveau +1": "Level +1",
  "Zone": "Zone",
  "XP gagnée": "XP gained",
  "Marge": "Margin",
  "Niveaux lus dans Client.txt (montée de niveau, zone générée ; villes et refuges ignorés). Avant la première montée de niveau lue, règle le niveau avec − / +. Les pénalités des niveaux 95 et plus ne sont pas comptées.": "Levels read from Client.txt (level up, generated area; towns and hideouts ignored). Before the first level up is read, set your level with − / +. Level 95+ penalties are not counted.",
  "Niveaux inconnus : entre dans une zone ou règle ton niveau.": "Levels unknown: enter an area or set your level.",
  "Zone trop haute : l'XP est réduite.": "Area too high: XP is reduced.",
  "Zone trop basse : l'XP est réduite.": "Area too low: XP is reduced.",
  "Idéal : le plus d'XP par monstre, sans pénalité.": "Ideal: the most XP per monster, no penalty.",
  "Pas de pénalité. Une zone plus haute donnerait plus d'XP par monstre.": "No penalty. A higher area would give more XP per monster.",
  "XP": "XP",
  // Calculatrice en jeu (19/12/2026).
  "Exalted": "Exalted",
  "Divine": "Divine",
  "Glisser pour déplacer la calculatrice (elle reste à cette place)": "Drag to move the calculator (it stays there)",
  "Calculatrice": "Calculator",
  "calculatrice": "calculator",
  "Calculatrice ({touche})": "Calculator ({touche})",
  "Fermer la calculatrice": "Close the calculator",
  "Ouvrir ou fermer la calculatrice": "Open or close the calculator",
  "Reprendre ce résultat": "Reuse this result",
  "Clavier actif : Entrée pour le résultat, Échap pour rendre la main au jeu": "Keyboard on: Enter for the result, Esc to hand control back to the game",
  "Clique ici pour taper au clavier": "Click here to type on the keyboard",
  "Clavier actif · Échap : retour au jeu": "Keyboard on · Esc: back to the game",
  "Clique l'affichage pour le clavier": "Click the display to use the keyboard",
  "Cours du marché en": "Market rates in",
  "Unité": "Unit",
  "réessayer": "retry",
  "Chargement des cours…": "Loading rates…",
  "Ajoute au calcul le cours de 1 {nom} en {unite}": "Adds the rate of 1 {nom} in {unite} to the calculation",
  "Division par zéro": "Division by zero",
  "Calcul incomplet": "Incomplete calculation",
  "Parenthèse en trop": "Extra parenthesis",
  "Parenthèse manquante": "Missing parenthesis",
  "Nombre illisible": "Unreadable number",
  "Caractère non permis": "Character not allowed",
  "Résultat trop grand": "Result too large",
  "Actualiser les cours des devises": "Refresh currency rates",
  "actualisation…": "refreshing…",
  "actualiser": "refresh",
  "moins": "fewer",
  "toutes": "all",
  // Comparaison de deux objets (overlay)
  EHP: "EHP",
  écart: "difference",
  "Comparé à la référence": "Compared with the reference",
  "Comparé à l'objet copié avant": "Compared with the previously copied item",
  "Mêmes résistances": "Same resistances",
  "Référence : {nom} (pas comparable : autre emplacement, compétence ou build)":
    "Reference: {nom} (not comparable: other slot, skill or build)",
  "Cet objet est la référence": "This item is the reference",
  "Comparer les suivants à cet objet": "Compare the next items with this one",
  "retirer la référence": "clear reference",
  "9 fois sur 10 au plus {cout}":
    "9 times out of 10 at most {cout}",
  "Acheter la base":
    "Buy the base",
  "Ouvrir la Forge":
    "Open the Forge",
  "Ouvre le site de trade sur cette base neuve, niveau d'objet {n} ou plus, dans la ligue des Réglages.":
    "Opens the trade site on this new base, item level {n} or higher, in the league from Settings.",
  "Aucune version à un mod de moins n'a une chance sur deux de finir avec ce budget.":
    "No version with one mod less has an even chance of finishing within this budget.",
  "Augur génère l'objet de la cible en entier, depuis une base neuve ou ton objet copié : plan de Forge, coût, chance de finir dans ton budget. Une cible impossible est ramenée à la version faisable la plus proche.":
    "Augur generates the whole target item, from a fresh base or your copied item: Forge plan, cost, chance of finishing within your budget. An impossible target is brought back to the closest feasible version.",
  "Base de la cible":
    "Target's base",
  "Cible irréaliste : Augur vise la version faisable la plus proche.":
    "Unrealistic target: Augur aims for the closest feasible version.",
  "Coût ou gain approximatif (poids estimés, autre base que l'objet porté, build en partie traduit).":
    "Approximate cost or gain (estimated weights, base differs from the worn item, build partly translated).",
  "Craft généré depuis la cible":
    "Craft generated from the target",
  "Dans ton budget, avec un mod de moins :":
    "Within your budget, with one mod less:",
  "Depuis ton objet copié ({base}, niveau d'objet {ilvl}), budget {budget}.":
    "From your copied item ({base}, item level {ilvl}), budget {budget}.",
  "Depuis une base {base} neuve, niveau d'objet {ilvl}, budget {budget}.":
    "From a fresh {base} base, item level {ilvl}, budget {budget}.",
  "Départ":
    "Start",
  "Forge ne trouve pas de chemin vers l'objet complet sur cette base.":
    "Forge finds no path to the full item on this base.",
  "Générer":
    "Generate",
  "Mon objet copié (Ctrl+Alt+C)":
    "My copied item (Ctrl+Alt+C)",
  "Objet complet":
    "Full item",
  "Ou acheter l'objet":
    "Or buy the item",
  "Plafonné par le niveau d'objet : {mod}, au mieux {minimum}":
    "Capped by item level: {mod}, at best {minimum}",
  "Rien d'équipé à cet emplacement dans le personnage actuel : pas de gain calculé.":
    "Nothing equipped in this slot on the current character: no gain computed.",
  "Sans {mods}":
    "Without {mods}",
  "Un plan de Forge pour l'objet complet et ses versions allégées : quelques secondes.":
    "One Forge plan for the full item and its lighter versions: a few seconds.",
  "ilvl auto":
    "auto ilvl",
  "impossible sur cette base":
    "impossible on this base",
  "plus de {n} préfixes : la base n'en porte pas plus":
    "more than {n} prefixes: the base can't hold more",
  "plus de {n} suffixes : la base n'en porte pas plus":
    "more than {n} suffixes: the base can't hold more",
  "s'exclut avec « {mod} »":
    "excludes “{mod}”",
  "{minimum} ou mieux":
    "{minimum} or better",
  "Écarté : {mod} ({raison})":
    "Dropped: {mod} ({raison})",
  "Acheter l'unique {nom}":
    "Buy the unique {nom}",
  "Améliorer l'objet porté : {cout}, gain {gain}":
    "Improve the worn item: {cout}, gain {gain}",
  "Améliorer l'objet porté : {mods}":
    "Improve the worn item: {mods}",
  "Arrêter":
    "Stop",
  "Budget total en exalts":
    "Total budget in exalts",
  "Chercher sur le trade":
    "Search on trade",
  "Crafter l'objet entier : {cout}, gain {gain}":
    "Craft the whole item: {cout}, gain {gain}",
  "Crafter l'objet entier sur une base {base} neuve":
    "Craft the whole item on a fresh {base} base",
  "Crafter la version faisable sur une base {base} neuve":
    "Craft the feasible version on a fresh {base} base",
  "Dans le budget : {cout} sur {budget}, gain cumulé {gain}.":
    "Within budget: {cout} of {budget}, combined gain {gain}.",
  "Deux voies par pièce, plusieurs plans de Forge chacune : une à quelques minutes.":
    "Two options per piece, several Forge plans each: one to a few minutes.",
  "Déjà atteint":
    "Already reached",
  "Emplacement {n} sur {total} : {slot}":
    "Slot {n} of {total}: {slot}",
  "Gain cumulé approximatif : les gains de chaque pièce ne s'additionnent pas exactement.":
    "Approximate combined gain: each piece's gains don't add up exactly.",
  "Pas de craft calculable : {raison}":
    "No craft can be computed: {raison}",
  "Plan de craft du build":
    "Build craft plan",
  "Planifier le build":
    "Plan the build",
  "Pour chaque pièce de la cible, Augur calcule les crafts qui améliorent l'objet porté et l'objet entier à crafter, puis choisit la meilleure combinaison dans ton budget total : une pièce peut prendre un craft moins cher pour en financer un autre. Les emplacements vides passent d'abord, les uniques s'achètent.":
    "For each piece of the target, Augur computes the crafts that improve the worn item and the whole item to craft, then picks the best combination within your total budget: a piece can take a cheaper craft to pay for another one. Empty slots come first, uniques are bought.",
  "Tout crafter : environ {cout}.":
    "Crafting everything: about {cout}.",
  "emplacement vide, à combler en premier":
    "empty slot, fill it first",
  "hors budget":
    "over budget",
  "Influence de la cible reprise : {influence}":
    "Target's influence kept: {influence}",
  "Path of Building n'a pas pu essayer certains objets : gain inconnu.":
    "Path of Building could not try some items: gain unknown.",
  "Budget total":
    "Total budget",
  "Répartir un budget sur l'équipement":
    "Split a budget across your gear",
  "Un budget pour tout l'équipement : Augur calcule les crafts de chaque objet porté, puis choisit au plus un craft par objet pour que le gain total de DPS et d'EHP soit le plus haut possible sans dépasser le budget. Un craft moins cher sur une pièce peut en financer un autre ailleurs.":
    "One budget for all your gear: Augur computes the crafts for each worn item, then picks at most one craft per item so that the total DPS and EHP gain is as high as possible without going over budget. A cheaper craft on one piece can pay for another one elsewhere.",
  "Monnaie du budget":
    "Budget currency",
  "Répartir le budget":
    "Split the budget",
  "Soit {montant} au cours du marché.":
    "That is {montant} at the market rate.",
  "au total":
    "in total",
  "Cours du marché inconnu : actualise les prix dans la Forge.":
    "Market rate unknown: refresh prices in the Forge.",
  "Objet {n} sur {total} : {slot}":
    "Item {n} of {total}: {slot}",
  "Plusieurs plans de Forge par objet porté : une à quelques minutes.":
    "Several Forge plans per worn item: one to a few minutes.",
  "Aucun craft rentable ne tient dans ce budget.":
    "No worthwhile craft fits in this budget.",
  "Répartition : {cout} sur {budget}, gain total {gain}.":
    "Split: {cout} of {budget}, total gain {gain}.",
  "Le meilleur craft de chaque pièce : environ {cout} pour {gain}.":
    "The best craft on every piece: about {cout} for {gain}.",
  "Rien à crafter : {raison}":
    "Nothing to craft: {raison}",
  "Rien sur cette pièce : le budget rapporte plus ailleurs.":
    "Nothing on this piece: the budget earns more elsewhere.",
  "Avec plus de budget : {craft}, {cout}, gain {gain}":
    "With more budget: {craft}, {cout}, gain {gain}",
  "Gain total approximatif : les gains de chaque pièce ne s'additionnent pas exactement.":
    "Approximate total gain: each piece's gains don't add up exactly.",
  "Démarrage automatique":
    "Automatic start",
  "Désactivé":
    "Off",
  "Augur démarre seulement quand tu le lances.":
    "Augur only starts when you launch it.",
  "Avec Windows":
    "With Windows",
  "Augur démarre à l'ouverture de la session Windows, réduit dans la zone de notification (près de l'horloge), prêt tout de suite.":
    "Augur starts when you sign in to Windows, minimized to the notification area (next to the clock), ready right away.",
  "Au lancement du jeu":
    "When the game starts",
  "Augur démarre aussi avec Windows, mais en veille dans la zone de notification : Path of Building n'est démarré qu'à l'ouverture du jeu. Windows ne peut pas lancer une application au démarrage d'un jeu sans droits administrateur, d'où cette veille légère.":
    "Augur also starts with Windows, but idles in the notification area: Path of Building only starts once the game opens. Windows cannot launch an app when a game starts without administrator rights, hence this light idle mode.",
  "Lancé à la main, Augur ouvre toujours sa fenêtre. L'icône de notification la rouvre à tout moment. La désinstallation retire le démarrage automatique.":
    "Launched by hand, Augur always opens its window. The notification icon reopens it at any time. Uninstalling removes the automatic start.",
  "Comparer avec les objets en vente : deux recherches sur le site de trade par objet porté, aux limites de GGG.":
    "Compare with items for sale: two trade site searches per worn item, within GGG's limits.",
  "Message au vendeur copié : colle-le dans le chat du jeu.":
    "Seller message copied: paste it into the game chat.",
  "Aucun craft ni achat rentable ne tient dans ce budget.":
    "No worthwhile craft or purchase fits this budget.",
  "Aucun objet en vente qui rapporte plus dans ce budget.":
    "No item for sale gains more within this budget.",
  "Copier le message au vendeur":
    "Copy the seller message",
  "Recherche des objets en vente arrêtée ({raison}) : les pièces suivantes n'ont que des crafts.":
    "Search for items for sale stopped ({raison}): the following pieces only have crafts.",
  "{montant} {devise}":
    "{montant} {devise}",
  "Acheter {objet} ({base}) : {prix}, soit {cout}":
    "Buy {objet} ({base}): {prix}, i.e. {cout}",
  "En vente : {objet} ({base}), {prix}, soit {cout}":
    "For sale: {objet} ({base}), {prix}, i.e. {cout}",
  "vendeur {nom}":
    "seller {nom}",
  "achat instantané":
    "instant buyout",
  "Filtrer les mods (ex. life, cold res, spell)…":
    "Filter mods (e.g. life, cold res, spell)…",
  "Filtrer les mods":
    "Filter mods",
  "Effacer":
    "Clear",
  "Aucun mod ne correspond à « {filtre} ».":
    "No mod matches “{filtre}”.",
  "Général":
    "General",
  "Overlay et raccourcis":
    "Overlay and shortcuts",
  "Cotes et recherches":
    "Pricing and searches",
  "Mises à jour et aide":
    "Updates and help",
  "sur un objet en jeu : sa cote seule, sans comparaison":
    "on an item in game: its price only, without comparison",
  "ouvre la calculatrice en jeu":
    "opens the in-game calculator",
  "dans cette fenêtre : change de page":
    "in this window: switches page",
  "Sommaire des réglages":
    "Settings contents",
  "Personnage non relu : {raison}":
    "Character not read back: {raison}",
  "Plan calculé : l'overlay le suit en jeu (Ctrl+Alt+C).":
    "Plan computed: the overlay follows it in game (Ctrl+Alt+C).",
  "Plan {nom} supprimé.":
    "Plan {nom} deleted.",
  "Forge n'a pas pu charger ses données : {raison}":
    "Forge could not load its data: {raison}",
  "Suivi arrêté : l'overlay ne suit plus de plan.":
    "Tracking stopped: the overlay no longer follows a plan.",
  "L'overlay suit ce plan en jeu (Ctrl+Alt+C).":
    "The overlay follows this plan in game (Ctrl+Alt+C).",
  "L'écart n'a pas pu être calculé : {raison}":
    "The gap could not be computed: {raison}",
  "Chargement…":
    "Loading…",
  "Réessayer":
    "Retry",
  "Fermer":
    "Close",
  "(PoE 2 seulement)":
    "(PoE 2 only)",
  "Augur suit tes changements de zone (Atlas Ledger, suivi d'XP).":
    "Augur follows your zone changes (Atlas Ledger, XP tracking).",
  "Cible {jeu} : où je vais":
    "{jeu} target: where I'm going",
  "Colle le code Path of Building de ton personnage : l'overlay comparera chaque objet copié.":
    "Paste your character's Path of Building code: the overlay will compare every copied item.",
  "Craft et budget":
    "Craft and budget",
  "En jeu : raccourcis et dernier objet":
    "In game: shortcuts and last item",
  "Journal du jeu trouvé":
    "Game log found",
  "L'overlay compare chaque objet copié à ton équipement.":
    "The overlay compares every copied item with your gear.",
  "Lance le jeu ou indique où se trouve Client.txt.":
    "Start the game or tell Augur where Client.txt is.",
  "Les cotes et les prix viennent de cette ligue. Change-la dans Réglages si besoin.":
    "Prices come from this league. Change it in Settings if needed.",
  "Ligue : {ligue}":
    "League: {ligue}",
  "Nouvel objet analysé":
    "New item analysed",
  "Pas encore en PoE 1 : importe une cible pour un craft proposé par emplacement (onglet Personnage et cible), ou répartis ton budget ci-dessous.":
    "Not in PoE 1 yet: import a target for a craft proposed per slot (Character and target tab), or split your budget below.",
  "Personnage et cible":
    "Character and target",
  "Personnage importé":
    "Character imported",
  "Personnage {jeu} : où j'en suis":
    "{jeu} character: where I am",
  "PoE 2 seulement. En PoE 1, Ctrl+C sur un objet donne déjà sa cote poe.ninja dans l'overlay.":
    "PoE 2 only. In PoE 1, Ctrl+C on an item already shows its poe.ninja price in the overlay.",
  "Pour bien démarrer":
    "Getting started",
  "Sections de Copilot":
    "Copilot sections",
  "Trouver Client.txt":
    "Find Client.txt",
  "{n} sur {total} fait":
    "{n} of {total} done",
  "Aller à une page, un réglage, une action…":
    "Go to a page, a setting, an action…",
  "Aperçu à jour : le plan se recalcule à chaque changement.":
    "Live preview: the plan is recomputed on every change.",
  "Calcul en direct…":
    "Computing live…",
  "Garder ce plan dans l'historique":
    "Keep this plan in the history",
  "Importer mon personnage (code Path of Building)":
    "Import my character (Path of Building code)",
  "Page":
    "Page",
  "Palette de commandes":
    "Command palette",
  "Passer à PoE 1":
    "Switch to PoE 1",
  "Passer à PoE 2":
    "Switch to PoE 2",
  "Rechercher une commande":
    "Search for a command",
  "Rechercher…":
    "Search…",
  "Rien ne correspond.":
    "Nothing matches.",
  "Réglage":
    "Setting",
  "Suivre ce plan en jeu":
    "Follow this plan in game",
  "dans cette fenêtre : cherche une page, un réglage ou une action":
    "in this window: finds a page, a setting or an action",
  "↑ ↓ pour choisir · Entrée pour lancer · Échap pour fermer":
    "↑ ↓ to choose · Enter to run · Esc to close",
  // Plan de la Forge : vues Ligne et Arbre
  "Affichage du plan": "Plan view",
  Ligne: "Line",
  "Le chemin recommandé en ligne droite, les ratés sous chaque étape":
    "The recommended path in a straight line, misses under each step",
  Arbre: "Tree",
  "Toutes les situations, abandons et objectif fusionnés": "Every situation, with abandons and goal merged",
  "Les sorties plus rares sont regroupées (+N)": "Rarer outcomes are grouped (+N)",
  "Cacher sous": "Hide below",
  abandon: "abandon",
  "Chance d'abandonner l'objet à cette étape": "Chance of abandoning the item at this step",
  "Essais en moyenne sur cette étape": "Average tries on this step",
  "Tu es ici": "You are here",
  "+{n} cas plus rares ({p})": "+{n} rarer cases ({p})",
  "Suis la ligne verte : la monnaie de chaque étape, la chance de passer à la suivante, et dessous ce qu'il faut faire si ça rate. « reste » est le coût espéré pour finir depuis cette étape.":
    "Follow the green line: the currency for each step, the chance to reach the next one, and below it what to do if it misses. \"remaining\" is the expected cost to finish from that step.",
  "Clique une case pour voir son chemin.": "Click a box to see its path.",
  "Revenir à la première case": "Back to the first box",
  Recentrer: "Recenter",
  "Chaque case est un état de l'objet et la monnaie à utiliser ; « reste » est le coût espéré pour finir depuis cet état, ✕ la chance d'abandonner l'objet. Flèches épaisses : chances élevées ; en vert vif, le chemin recommandé.":
    "Each box is a state of the item and the currency to use; \"remaining\" is the expected cost to finish from that state, ✕ the chance of abandoning the item. Thick arrows: high chances; bright green: the recommended path.",
  "Mini-carte de l'arbre": "Tree minimap",
  "Le chemin recommandé en ligne droite, de la base à l'objectif ; sous chaque étape, quoi faire si ça rate.":
    "The recommended path in a straight line, from the base to the goal; under each step, what to do if it misses.",
  "Toutes les situations de l'objet en cases reliées : une seule case pour les abandons, le chemin recommandé en vert, des flèches plus épaisses quand la chance est grande.":
    "Every situation of the item as linked boxes: a single box for abandons, the recommended path in green, thicker arrows when the chance is high.",
  "Affichage du plan de la Forge": "Forge plan view",
  "Plan de la Forge": "Forge plan",
  Tableau: "Table",
  "Une ligne par situation de l'objet : quoi utiliser, chance d'avancer, coût restant":
    "One row per item situation: what to use, chance to progress, remaining cost",
  "Chemin recommandé ({n})": "Recommended path ({n})",
  "Toutes les situations ({n})": "All situations ({n})",
  "Si l'objet est…": "If the item is…",
  Utilise: "Use",
  "Chance d'avancer": "Chance to progress",
  "TON OBJET": "YOUR ITEM",
  "DÉPART": "START",
  "Abandonner l'objet, repartir d'une base": "Abandon the item, start from a new base",
  "Trouve la ligne qui ressemble à ton objet : elle dit quelle monnaie utiliser. « Chance d'avancer » : la chance que l'objet se rapproche de l'objectif à cet essai.":
    "Find the row that matches your item: it tells you which currency to use. \"Chance to progress\": the chance the item gets closer to the goal on this try.",
  "Une ligne par situation de l'objet : la monnaie à utiliser, la chance d'avancer et le coût restant. La ligne de ton objet est en haut.":
    "One row per item situation: the currency to use, the chance to progress and the remaining cost. Your item's row is at the top.",
  Organigramme: "Flowchart",
  "Une monnaie, puis une question sur l'objet : Oui continue à droite, Non dit quoi faire":
    "A currency, then a question about the item: Yes goes right, No says what to do",
  "Le chemin recommandé en « si / alors » : une monnaie, puis une question sur l'objet. Oui continue à droite, Non dit quoi faire juste en dessous.":
    "The recommended path as \"if / then\": a currency, then a question about the item. Yes goes right, No says what to do just below.",
  "Utilise la monnaie, puis réponds à la question : Oui, passe à la case de droite ; Non, suis ce qui est écrit dessous.":
    "Use the currency, then answer the question: Yes, move to the box on the right; No, follow what is written below.",
  Oui: "Yes",
  Non: "No",
  "Objet fini ?": "Item done?",
  "{mod} obtenu ?": "{mod} rolled?",
  "L'objet devient {rarete} ?": "Item becomes {rarete}?",
  "Mauvais mod retiré ?": "Bad mod removed?",
  "Ça a marché ?": "Did it work?",
  "Acheter une base neuve": "Buy a fresh base",
  "Ouvre le site de trade sur la base neuve du plan, dans la ligue des Réglages.":
    "Opens the trade site on the plan's fresh base, in the league from Settings.",
  "Bases neuves": "Fresh bases",
  "Indique ce que tu possèdes : la Forge n'utilise que ces monnaies (et les Omens, Essences… que tu as) et choisit la méthode qui a la meilleure chance de finir l'objet sans rien racheter. Les monnaies sans quantité sont écartées.": "Enter what you own: Forge only uses these currencies (and the Omens, Essences… you have) and picks the method with the best chance to finish the item without buying anything. Currencies with no quantity are left out.",
  "Chance de réussir avec les essais que ton stock permet": "Chance to succeed with the tries your stock allows",
  "Avec ton stock": "With your stock",
  "il te manque : {nom}": "you lack: {nom}",
  "{n} essais ({nom} limite)": "{n} tries ({nom} limits)",
  "Indique ce que tu possèdes : la Forge n'utilise que ces monnaies et choisit le plan qui a la meilleure chance de finir l'objet sans rien racheter ; chaque méthode de spam dit sa chance avec les essais que ton stock permet. Les bases neuves ne sont pas comptées.": "Enter what you own: Forge only uses these currencies and picks the plan with the best chance to finish the item without buying anything; each spam method shows its chance with the tries your stock allows. Fresh bases are not counted.",
  "Je n'ai que… (crafter avec mes monnaies)": "I only have… (craft with my currencies)",
  "Chercher une monnaie, un Omen, une Essence…": "Search a currency, an Omen, an Essence…",
  "Chercher une monnaie": "Search a currency",
  "Bases neuves en réserve": "Fresh bases on hand",
  "au besoin": "as needed",
  "Tout remettre à zéro": "Reset all",
  "Quantité de {nom}": "Quantity of {nom}",
  "Aucune monnaie ne correspond.": "No currency matches.",
  "Avec ce que tu as": "With what you have",
  "de finir l'objet sans rien racheter ({n} crafts simulés, meilleur de {p} plans comparés).": "to finish the item without buying anything ({n} simulated crafts, best of {p} plans compared).",
  "Tu as": "You have",
  "En moyenne": "On average",
  "9 fois sur 10": "9 times out of 10",
  "Manque": "Short",
  "Pour finir 9 fois sur 10, il te faudrait : {liste}.": "To finish 9 times out of 10, you would need: {liste}.",
  "Mises de côté (trop justes, un plan sans elles finit plus souvent) : {liste}.": "Set aside (too scarce, a plan without them finishes more often): {liste}.",
  "Non utilisées par ce plan : {liste}.": "Not used by this plan: {liste}.",
  "{n} monnaie indiquée": "{n} currency entered",
  "{n} monnaies indiquées": "{n} currencies entered",
};
