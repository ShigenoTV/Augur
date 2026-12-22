# Prix estimé dans l'overlay (PoE 2)

Demande de Max du 18/11/2026 (check-list d'idées du 11/11, « prix estimé »).

## Ce que l'overlay affiche

| Objet copié | Prix | Comment |
| --- | --- | --- |
| Monnaies, essences, Omens, runes, Soul Cores, catalyseurs, fragments, gemmes brutes, gemmes de lignée, Idols… | automatique | cote du marché (échange de devises officiel de GGG, poe.ninja en secours), en Exalted ou en Divine dès 1 Divine ; pour une pile, prix de la pile et prix à l'unité |
| Uniques et rares identifiés | sur raccourci (**Ctrl+D**, Alt+D avant le 18/12/2026, modifiable dans Réglages) | cote du site de trade, lancée depuis le PC du joueur |
| Magiques, normaux, rares non identifiés | aucun | Alt+U ouvre toujours la recherche d'upgrades |

Le prix ne dépend pas du personnage importé : une monnaie n'affiche que son prix, et un unique
ou un rare reste cotable sans personnage. Aucune source n'est nommée dans l'appli (règle de Max).

## Cote du marché : échange de devises officiel, poe.ninja en secours

Décision de Max du 04/12/2026 : les prix des devises PoE 2 viennent de l'échange de devises
officiel de GGG ; poe.ninja ne sert plus que de secours. PoE 1 reste sur poe.ninja.

- API publique, sans OAuth : `GET https://web.poecdn.com/api/currency-exchange/poe2/<heure>`
  (horodatage unix tronqué à l'heure). Un « digest » par heure terminée, toutes ligues : pour chaque
  paire d'objets (chemins `Metadata/Items/...`), volumes échangés et ratios extrêmes de l'heure.
  L'heure en cours n'est jamais servie.
- `crates/poe2-core/src/echange.rs` (pur) cumule les 3 dernières heures de la ligue des Réglages :
  l'Exalted vaut 1, la Divine puis la Chaos sont cotées d'abord, puis chaque objet d'après ses
  échanges contre ces trois devises. Prix d'un échange = rapport des volumes (prix moyen payé) ;
  sans volume, milieu des ratios de l'heure, presque sans poids. Moyenne géométrique pondérée par
  la valeur échangée. Les cours sont remis au format des pages poe.ninja, si bien que l'overlay, la
  Forge et la cote trade les lisent sans changement.
- `crates/poe2-core/data/echange.json` relie chemin interne, nom anglais, page et identifiant
  courts (`exalted`, `divine`, `omen-of-light`…). Généré par `tools/gamedata/echange_data.py`
  (RePoE `base_items.json`, plus les pages poe.ninja pour les identifiants), et complété à chaque
  mise à jour des données (`mise_a_jour.py`).
- `apps/desktop/src-tauri/src/poe2_exchange.rs` télécharge chaque heure une seule fois (une heure
  passée ne change plus), la réduit à la ligue et la garde en mémoire : au plus une requête par
  heure. Une heure n'est demandée que 15 minutes après sa fin (un 404 trop tôt peut rester en cache
  chez le CDN). Requêtes sous le budget manager (`X-Rate-Limit-*`) ; au premier refus (429, 403,
  erreur serveur), plus aucune requête pendant l'attente donnée par GGG (10 minutes par défaut).
- Secours poe.ninja : si l'échange ne répond pas, ou ne connaît pas l'objet (overlay), ou s'il
  manque une monnaie suivie par la Forge (le relevé Forge prend aussi les pages poe.ninja, et le
  cours officiel l'emporte quand il existe).
- Cours faussés (décision de Max du 07/12/2026) : un objet peu échangé peut être coté à un prix
  absurde par quelques échanges en Divine (05/12 : Artificer's Orb 27 ex contre 1,8 sur poe.ninja,
  Greater Regal 47 ex contre 1,6). Quand le cours officiel s'écarte de plus de ×2 du prix
  poe.ninja, Augur garde celui de poe.ninja (`echange::corriger_ecarts`). Overlay : page poe.ninja
  de la catégorie de l'objet (et des devises), gardée 30 min ; Forge : les pages poe.ninja du
  relevé. Sans réponse de poe.ninja, le cours officiel reste tel quel.

### poe.ninja (secours)

- `crates/poe2-core/src/cote.rs` choisit les pages « échange » à lire d'après le nom de l'objet,
  puis cherche l'objet par son nom (`items[].name`, et « Nom (Level N) » pour les gemmes brutes et
  les Flux). poe.ninja PoE 2 n'a pas de page d'uniques (404, vérifié le 18/11/2026).
- `apps/desktop/src-tauri/src/poe2_price.rs` télécharge une page à la demande et la garde
  30 minutes : relire des objets de la même famille ne refait aucune requête.

## Cote trade (équipement de toute rareté)

Décision de Max du 18/11/2026 : « faire comme Awakened PoE Trade / Exiled Exchange 2 ».

- Un appui sur le raccourci = une cote = deux requêtes : `POST /api/trade2/search/poe2/<ligue>`
  puis `GET /api/trade2/fetch/<10 ids>?query=<id>` (les 10 annonces en ligne les moins chères).
- Les requêtes passent par le budget manager (`crates/augur-ratelimit`), qui suit les en-têtes
  `X-Rate-Limit-*` de GGG. Si le créneau n'arrive pas en 8 secondes, ou au premier 429, Augur
  s'arrête et affiche l'attente demandée par GGG. Aucune requête n'est faite sans appui du joueur.
- Recherche : l'unique par son nom et sa base ; le rare par sa base et ses mods explicites à au
  moins 80 % de leur valeur (même règle que la recherche de l'objet cible). Les mods que le trade
  ne sait pas chercher sont comptés et signalés sous l'overlay. L'objet normal (blanc, demande de
  Max du 13/12/2026) par sa base seule : rareté normale, niveau d'objet au moins égal, qualité au
  moins égale s'il en a, même état de corruption, sans filtre de mod (les implicites sont ceux de
  la base). Le prix affiché est suivi de « Objet normal : cote de la base seule, à prendre comme un
  ordre d'idée » : beaucoup de bases s'affichent au prix plancher. L'objet magique (13/12/2026,
  « tous les types de rareté ») comme le rare : sa base (retrouvée dans son nom, sinon sa
  catégorie) et ses mods explicites à au moins 80 %, rareté magique. Un rare ou un unique non
  identifié : sa base, rareté et niveau d'objet (sauf unique), filtre « non identifié ».
- Mods choisis par le joueur (demande de Max du 13/12/2026, comme Exiled Exchange 2) : après une
  cote, la colonne de droite de l'overlay liste les mods explicites de l'objet (fracturés et
  désacralisés compris). Chaque mod se coche ou se décoche, et sa valeur demandée (80 % de celle de
  l'objet par défaut) s'ajuste avec − / + ou la molette : tout à la souris, car l'overlay ne prend
  jamais le focus clavier au jeu. Une case « Toutes les bases » cherche la catégorie (« toutes les
  bottes ») au lieu de la base. Par défaut, la liste est cochée comme la cote automatique (tous
  les mods cherchables d'un rare ou d'un magique ; aucun pour un unique, cherché par son nom).
  « Relancer la cote avec ces mods », ou Alt+D une fois la liste modifiée, fait une seule recherche
  avec ces mods, sans élargissement automatique, sous le même budget `X-Rate-Limit-*`. Un mod que le
  trade ne sait pas chercher reste grisé. Code : `cote::mods_trade`, `cote::recherche_choisie`,
  `overlay/TradeModsPanel.tsx`.
- Totaux, comme Exiled Exchange 2 (13/12/2026 : chercher chaque mod tel quel ne trouvait presque
  jamais d'annonce) : les résistances élémentaires sont réunies en « total Elemental
  Resistance », la résistance au chaos, les attributs, la vie, le mana et la vitesse de déplacement
  sont cherchés en totaux du site (`pseudo.pseudo_total_…`), d'où qu'ils viennent sur l'annonce.
  Sur une pièce d'armure, les mods locaux de défense (« +# to Armour », « #% increased Armour »…)
  sont remplacés par la défense totale de l'objet (« Armour: 458 », filtre `equipment_filters` à
  80 %). Vaut aussi pour la cote automatique d'un rare ou d'un magique.
- Tablettes (19/12/2026, retour de Max : « la cote ne prend pas en compte les tablettes ») : les
  bases de la 1.0 (« Overseer Tablet », « Ritual Tablet »…, plus « Precursor » dans le nom) sont
  retrouvées dans le nom d'une tablette magique, la catégorie du site est `map.tablet`, et les mods
  de tablettes (domaine `tablet` de RePoE) sont reliés à leurs stats de trade dans
  `trade-stats.json` (`trade_stats.py --mods`). Les utilisations restantes sont exigées au moins
  égales (stat `pseudo.pseudo_number_of_uses_remaining`, comme Exiled Exchange 2), dans un groupe à
  part que l'élargissement garde. Une tablette magique s'élargit comme un rare (au moins un de ses
  deux mods, puis toutes les tablettes). Le mode d'emploi (« Can be used in a personal Map
  Device… ») n'est ni cherché ni signalé. Requêtes vérifiées le 19/12 depuis le navigateur du PC
  (200 ; « Treasurer's Overseer Tablet of Shrines » : 0 annonce avec les deux mods, 191 avec au
  moins un).
- Wombgifts (21/12/2026, retour de Max : « l'appli ne gère pas les wombgifts pour savoir combien ça
  coûte ») : copiés en « Rarity: Currency » (classe `Wombgifts`), mais ni empilables, ni sur
  l'échange de devises officiel, ni cotés par poe.ninja (vérifié le 21/12). Leur niveau d'objet
  fixe celui de l'objet qu'ils donnent dans le Genesis Tree : ils se cotent sur le trade, par leur
  type et leur niveau d'objet comme plancher, sans filtre de rareté ni élargissement. Ctrl+C
  affiche « Ctrl+D pour coter sur le trade », Ctrl+D lance la cote directement.
- Monnaies sans cours (21/12/2026, « check toutes les currency » de Max) : les 759 objets
  « Currency » de PoE 2 passés dans la cote. 602 ont un cours (échange officiel ou poe.ninja). Une
  soixantaine de vraies monnaies n'en ont pas, car trop peu échangées sur les 3 dernières heures
  (Omens d'Alchemy/Coronation, Answered Prayers, artefacts d'Expedition, Vision Runes, Legacy of…
  d'Olroth, Thaumaturgic Flux de certains niveaux, Calamity Fragments…). En secours, Ctrl+D les
  cherche sur le trade par leur nom seul ; le prix d'une annonce est celui d'une unité, la cote
  vaut la pile copiée (prix unitaire affiché à côté). Le Ctrl+C affiche le raccourci.
- Audit « tout coter » (21/12/2026, demande de Max : « assure-toi que le check price price tous les
  items, mods et currency ») :
  - objets : les 36 classes (armes, armures, bijoux, joyaux, charmes, flacons, reliques, pierres de
    passage, pièges…) en normal, magique et rare, et les 900 uniques, ont une recherche. Il
    manquait les pierres de passage magiques (base « Waystone (Tier N) » retrouvée dans le nom) et
    l'« Incense Relic » ;
  - mods : `trade-stats.json` ne connaissait que les lignes de Forge et des tablettes (694). Il
    prend maintenant toutes les stats explicites du site (`trade_stats.py --toutes`, 3 259), plus
    les stats `sanctum.` des reliques. Les mods sur plusieurs lignes sont réunis
    (`cote::reunir_lignes`), et une valeur négative est aussi cherchée sous « # ». Reste sans stat
    quelques mods que le site n'a pas encore (Puppet Master des Conquerors) ;
  - 22/12, retour de Max sur l'Original Sin (« Exiled Exchange 2 connaît ces lignes ») : les mods
    d'uniques passent aussi. La valeur fixe d'un unique en copie avancée (« 144(120)% ») est lue
    comme une plage (120-120). Un texte fixe du site (« … is 0 ») se cherche sans valeur
    (`fixe`). Un texte sans nombre qui vaut une valeur (« Curse Enemies with Enfeeble on Block » =
    100) prend cette valeur (`valeur`). Une stat « à option » (« # to Level of all Arc Skills »,
    « Legacy of Gold », joyaux Timeless…) est cherchée par son option (`option`, `value.option` du
    site). On passe à 4 839 stats, et 99 % des lignes de mods des uniques PoE 2 (données PoB) sont
    reconnues ;
  - 22/12, « vérifie s'il n'y en a pas d'autres » : la cote ne cherchait jamais les implicites, les
    enchantements de corruption ni les runes. `trade-stats.json` garde maintenant aussi leurs
    identifiants (`implicit`, `enchant`, `rune`, `skill` ; 5 596 textes). Les lignes de ces genres
    sont proposées décochées avec leurs identifiants à elles (« (implicit) » dans le libellé),
    comme dans Exiled Exchange 2, et les implicites comptent dans les totaux (résistances,
    attributs…). Un « Grants Skill » est cherché par sa stat `skill.`. Une ligne que le site ne
    cherche pas sous ce genre n'est pas proposée. Couverture : implicites des bases PoE 2 289/291,
    enchantements de corruption 109/110, runes/Soul Cores/yeux abyssaux 478/490, lignes des
    uniques PoE 2 (PoB) au-delà de 98 %. Ce qui reste n'existe pas sur le site : « Grants Skill:
    Parry / Raise Shield » des bases, « Has # Augment Sockets » (propriété de l'objet), lignes
    descriptives des runes (« Upgrades a socketed Rune »), noms internes de PoB ;
  - monnaies : voir plus haut (secours trade).
- Fourchette : bas, médiane, haut des annonces lues, la moins chère écartée dès 5 annonces (prix
  d'appel). Les devises sont converties avec la cote du marché.
- Sous l'overlay, « N annonces comparables en ligne : voir sur le trade » ouvre les résultats.

## Cote seule : Ctrl+D (ex-Alt+D) sans Ctrl+C préalable

Demande de Max du 15/12/2026 : « avoir un check price seul, pas forcément qu'on ait Copilot avec ».

- Jeu au premier plan, Alt+D sur un objet survolé : Augur envoie **un** Ctrl+C au jeu, lit
  l'objet copié et ouvre l'overlay en « cote seule » : nom, base et prix, sans comparaison au
  personnage ni conseil Forge. L'équipement est coté sur le trade (avec le panneau des mods), les
  monnaies, gemmes, etc. par la cote du marché. Ctrl+C reste l'entrée du Copilot complet.
- Le raccourci de cote est pris quand le jeu est au premier plan (ou l'overlay affiché), et rendu
  dès qu'on passe à une autre fenêtre (`shortcuts::sync_price_key`, toutes les 150 ms).
- Alt (et Maj) tenus pour le raccourci sont relâchés le temps du Ctrl+C, sinon le jeu ferait la
  copie détaillée (Ctrl+Alt+C) ; une touche neutre (0xE8) évite l'ouverture du menu Windows. Ils
  sont remis ensuite (`quick_price::copy_sequence`).
- Curseur sur l'overlay (choix des mods), ou même objet que celui affiché : Alt+D cote l'objet
  affiché avec les mods choisis, comme avant. Si le jeu n'a rien copié en 500 ms (rien sous le
  curseur), secours : cote de l'objet déjà affiché.
- Tous les types d'objet (vérifié le 15/12, test `cote_tous_les_types_d_objet`) : équipement de
  toute rareté, joyaux, flacons, charmes, pierres de passage, tablettes et reliques par le trade
  (bases hors Forge retrouvées dans le nom d'un magique, rare sans mod cherchable coté par sa
  base) ; monnaies, gemmes, essences, etc. par la cote du marché.
- Détail (demandes de Max du 15/12) : « Pour vendre vite » (5 % sous l'annonce la moins chère,
  la deuxième dès 5 annonces), puis les 8 annonces les moins chères lues (prix du vendeur et
  équivalent en Exalted, niveau d'objet, qualité, corruption, âge, type de vente Instant / En
  personne, compte du vendeur), puis les implicites, enchantements et runes (les explicites sont
  déjà dans le panneau des mods). Masqué en overlay compact. Code : `cote::annonces_detail`,
  `cote::prix_retenus`, `cote::prix_vente_rapide`, `overlay/QuickPriceDetails.tsx`.
- Un seul bloc (demande de Max du 16/12) : objet, prix, lien vers le trade et annonces dans la
  colonne de gauche, mods cherchés dans la colonne de droite, pied commun (Échap, Alt+D,
  épinglage). L'overlay se déplace, s'épingle et s'ajuste d'un tenant (`CopilotOverlay`, props
  `details` et `aside`).
- Annonces anciennes : un échange en personne en ligne depuis plus de 24 h est grisé et écarté
  du prix s'il reste au moins 3 annonces récentes. Une vente Instant Buyout n'est jamais grisée
  (toujours achetable, remarque de Max).
- Type de vente : la recherche le dit quand elle ne cherche qu'un type ; avec les deux, une
  annonce sans message au vendeur (`listing.whisper`) est comptée Instant Buyout. Non vérifié sur
  le site (il refuse le cloud) : à confirmer sur une vraie cote.
- Clic sur une annonce en personne : son message au vendeur (`listing.whisper`, tel quel) est
  copié dans le presse-papier (commande `copy_whisper`, « @… » sur une ligne seulement). Le joueur
  le colle lui-même dans le chat : rien n'est envoyé au jeu.
- Vendeurs (demande de Max du 15/12) : comme le menu du site de trade PoE 2, « Instant Buyout and
  In Person » (par défaut, `status: available`), « Instant Buyout » (`securable`) ou « In Person »
  (`online`, seul statut cherché avant le 15/12, qui laissait de côté les annonces Instant Buyout).
  Réglages > Cote trade, ou les trois boutons au-dessus des mods cherchés dans l'overlay (relance
  une cote). Vaut pour Alt+D seulement : Alt+U et Forge ouvrent le site, où le menu reste au choix.
- PoE 1 (15/12) : Alt+D copie aussi l'objet et affiche sa cote poe.ninja, sans comparaison au
  build (pas de cote trade en PoE 1).
- Règles GGG (https://www.pathofexile.com/developer/docs) : macro lancée par le joueur, une seule
  fonction, une seule action qui touche le jeu (le Ctrl+C, copie locale sans action serveur), et
  presse-papier lu une fois par appui. Pas de répétition, de minuterie ni de déclenchement
  automatique. Même principe qu'Awakened PoE Trade et Exiled Exchange 2.

La règle des 4 requêtes / 30 min visait l'échantillonnage automatique du trade par un backend,
qui n'a jamais été branché (voir [docs/archive.md](../archive.md)) ; elle ne s'applique pas à ces
cotes faites à la demande du joueur.

## À vérifier en jeu

Le site de trade refuse les requêtes venant du cloud : la cote trade n'a pas pu être essayée avant
le premier test de Max (Alt+D sur un unique, puis sur un rare).

## Tendance et limite du trade (18/12/2026, idée tirée d'Exiled Exchange 2)

- Objets empilables : sous le prix, la variation du cours sur 7 jours et une petite courbe
  (`sparkline` des pages poe.ninja, `PriceEstimate.trend`), même quand le prix vient de l'échange
  de devises officiel. Aucune source affichée.
- Cote trade : sous le lien des annonces, les recherches encore permises par GGG dans la fenêtre
  la plus serrée (« encore 3 recherches permises sur 60 s »), lues dans le budget local
  (`BudgetManager::view_for`, en-têtes `X-Rate-Limit`). En orange à 1 ou 0.

## Vitesse de la cote Ctrl+D (19/12/2026)

Retour de Max : la cote est un peu lente. D'où venait l'attente, dans l'ordre d'un appui :

1. Lecture du presse-papier toutes les 60 ms : l'objet copié attendait en moyenne ~30 ms.
2. Un client HTTP neuf à chaque cote : nouvelle connexion chiffrée (TLS) pour la recherche, puis
   une autre pour le `fetch` (même site), ~50 à 250 ms chacune.
3. Cours des devises (échange officiel + poe.ninja) lus **après** le `fetch`, l'un après l'autre :
   au premier appui de chaque heure, un fichier de l'échange (~3,5 Mo, ~0,4 s mesuré), et au
   premier appui après le lancement trois fichiers (~1,2 s) + poe.ninja (~0,35 s).

Corrections (aucune requête de plus au site de trade, limites `X-Rate-Limit` et arrêt au premier
refus inchangés, même User-Agent) :

- Clients HTTP partagés pour toute la durée de l'appli (trade, échange, poe.ninja) : la
  connexion reste ouverte entre la recherche, le `fetch` et les cotes suivantes.
- Les cours des devises partent en même temps que la recherche trade, et poe.ninja en même temps
  que l'échange officiel : leur temps est caché derrière celui du trade.
- Pendant l'attente de l'objet copié, le presse-papier est surveillé toutes les 10 ms, et la
  touche réveille tout de suite la surveillance.

Seul effet de bord : quand la recherche ne trouve aucune annonce, les cours des devises sont
quand même lus (une fois, puis gardés en mémoire comme avant).

### Relance avec les mods choisis (22/12/2026)

Retour de Max : après avoir coché, décoché ou changé une valeur, « Relancer la cote » donnait
presque toujours « Aucune annonce comparable », même avec « Toutes les bases ». La relance
n'envoyait que la recherche stricte (tous les mods cochés exigés), alors que la cote automatique
s'élargit. Elle s'élargit maintenant de la même façon si rien n'est trouvé : au moins la moitié
des mods cochés, puis toutes les bases (étape sautée si « Toutes les bases » est déjà coché).
La note « recherche élargie : au moins N mods sur M » le signale. Un bouton « Ouvrir la recherche
sur le trade ↗ » sous la liste des mods ouvre la dernière recherche dans le navigateur.
