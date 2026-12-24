# Moteur de calcul (`poe2-core`)

État au sprint 1 : squelette du moteur, archétype provisoire **sort à dégâts
directs**, mitigations défensives de base, traces de calcul, exécuteur des cas
golden et parseur d'objets. Deuxième archétype (Arc, fiche 09) : chaînes,
infusion, modificateurs conditionnels et cadence du panneau.

## Organisation

| Module | Rôle |
|---|---|
| `calc::modifier` | Modificateurs typés `base`, `added`, `increased`, `more`, `override`, avec leur source |
| `calc::moddb` | Évaluation générique `(base + added) × (1 + Σinc) × Π(1 + more)` |
| `calc::offense` | DPS d'un sort contre une cible |
| `calc::defense` | Résistances, armure, coup maximal encaissable |
| `calc::trace` | Arbre de calcul (texte et JSON) |
| `calc::golden` | Lecture et exécution des cas YAML personnage (`tests/golden/`), rapport Markdown pour la CI |
| `calc::formules` | Cas unitaires de formule du Theorycrafter (`tests/formules/`), rejoués par le moteur |
| `parser` | Texte Ctrl+C / Ctrl+Alt+C → objet structuré, qualité de catalyseur appliquée aux mods |

Le crate respecte la frontière de l'ADR-001 : aucune E/S réseau ni fichier,
aucune dépendance Tauri ou tokio. L'appelant fournit les textes.

## Hypothèses à valider par le Theorycrafter

Toutes ces formules sont au niveau de confiance **supposé**. Chacune doit
recevoir une fiche mécanique et des cas golden mesurés en jeu.

| Mécanique | Formule implémentée |
|---|---|
| Ordre des opérations | gemme + ajoutés × efficacité → conversions et gains (étape 1 compétence, étape 2 équipement) → × max(0, 1 + Σ increased du type final) → × Π more (plancher à 0 des increased cumulés) |
| Conversion (fiche 01) | à chaque étape, gains d'abord, calculés sur les montants d'avant l'étape (`degats` = total), puis conversions sur les montants gains compris, ramenées à 100 % par type source, sans enchaînement ; les dégâts convertis ou gagnés ne profitent que des modificateurs de leur type final |
| Qualité des mods (catalyseurs) | la copie Ctrl+C / Ctrl+Alt+C donne les valeurs **avant** qualité ; l'en-tête avancé marque les mods touchés (`— 40% Increased`) ; valeur réelle = tronc(valeur × (1 + p / 100)), au centième pour une valeur décimale, plages comprises ; sans effet sur « Unscalable Value » ni sur les runes (déjà comptées). **Mesuré** le 1er novembre 2026 sur l'amulette et l'anneau de Max (+3 → +4 à 40 %, 14 → 16 et 24 → 28 à 20 %), même règle en PoE 1 |
| Défenses des objets (fiche 07) | valeur locale = base × (1 + increased local / 100) × (1 + qualité / 100) (qualité multiplicative, **mesuré** sur 4 objets pour l'ES le 1er novembre 2026, PR #36 ; appliqué aussi à l'armure, l'évasion et la déflexion par hypothèse), puis Σ objets + plats globaux, × increased global × more global |
| Recharge de l'ES (fiche 07) | délai = 4 s / (1 + démarrage plus rapide) ; 12,5 % du maximum par seconde × (1 + increased) |
| Évasion et déflexion (fiche 06) | éviter = 1 − 1,25 P / (P + 0,3 É) ; déflexion = 150 % × (1 − P / (P + 0,12 D)) ; entre 0 et 95 % |
| Stats d'increased d'un sort | `damage`, `spell_damage`, `elemental_damage` (feu, froid, foudre), `<type>_damage` |
| Critique | chance = (base gemme + added) × increased × more, plafond 100 % ; multiplicateur moyen = 1 + chance × bonus ; bonus de base 100 % |
| Pénétration | ne fait pas descendre une résistance positive sous 0 ; sans effet sur une résistance négative |
| Résistances | min(Σ, maximum) ; maximum = 75 % + bonus, plafond absolu 90 % |
| Armure | réduction = A / (A + 10 × D) + `physical_damage_reduction`, plafond 90 % |
| Dégâts subis | `damage_taken` : × max(0, 1 + Σ increased) × Π more, appliqué au coup maximal encaissable |
| Réserve | vie + bouclier d'énergie ; contre le chaos, vie + ES / 2 (le chaos retire l'ES au double, fiche 07, I-01) |
| Pénalité de campagne | paramètre explicite `personnage.penalite_campagne` (ex. −60), ajouté aux résistances élémentaires avant plafonnement, sans effet sur le chaos (I-02) |
| Cadence et DPS (I-16, **mesuré**) | incantations par seconde = 1 / temps de base × (1 + Σ increased) × Π more ; le DPS utilise la cadence **arrondie à 2 décimales**, comme le panneau du jeu. Spell Totem = `cast_speed` more −25, Urgent Totems III = `cast_speed` increased +20 |
| Chaînes (fiche 09, **mesuré**) | `nombre_chaines` = plancher((chaînes de base du niveau + plancher(qualité × chaînes par qualité) + `number_of_chains` added) × increased × Π more) ; Dominus' Grasp = `number_of_chains` more +100 |
| Infusion (fiche 09, I-17) | `competence.infusion` (élément, dégâts more, chaînes). `conditions.infusion` : `panneau` par défaut (dégâts infusés, chaînes sans l'infusion, comme le panneau du jeu), `active` (dégâts et chaînes), `absente` (rien : DPS réel d'un build sans source d'infusion) |
| Modificateurs conditionnels | `condition: { mana_min_pct: 90 }` (Zenith II) : actif si `conditions.mana_pct` (100 par défaut, mana plein comme le panneau) ≥ 90 ; la borne incluse est supposée |
| Ailments à dégâts (`calc::ailments`, supposé) | ignite (20 % du feu du coup par s, 4 s), poison (20 % du physique et du chaos, 2 s), saignement (15 % du physique, 5 s) ; base = dégâts du coup avant mitigation, critiques compris. Chance : `<ailment>_chance` (added, × increased × more, avec `ailment_chance`) ; pour l'ignite, + Flammability = 20 × feu du coup / seuil d'ailment de la cible (`cible.seuil_ailments`, sinon table de Path of Building au niveau `cible.niveau`, par défaut niveau du perso plafonné à 85). Actifs = min(chance × coups/s × durée, maximum) ; maximum 1, poison 1 + `poison_stacks`. × magnitude (`<ailment>_magnitude`, `ailment_magnitude`) × vitesse (`<ailment>_faster`) × (1 − résistance feu ou chaos). Cible immobile (saignement non doublé). Sorties `dps_ignite`, `dps_poison`, `dps_saignement`, `chance_*`, `dps_ailments` et `dps_total` = `dps` + ailments ; `dps` reste le DPS du panneau |
| Arrondis | seulement la cadence du DPS (ci-dessus) ; les autres relèvent de l'affichage et des tolérances |

## Couverture des compétences (1.0)

Données : `crates/poe2-core/data/gemmes.json` (`tools/gamedata/extract_build_data.py`, RePoE
`skills.json` + `skill_gems.json`). Sur les 587 gemmes actives de PoB 2, 421 infligent des
dégâts ; 418 sont calculées. Lightning Bolt et Arc ont leur archétype ; les autres passent par la
formule générique, signalée « approximatif » sauf pour les compétences qui concordent avec Path of
Building PoE 2 sur le banc de simulation (`data/simulation.json`, voir plus bas).

- Second effet de la gemme (`alias`) : PoB enregistre le premier effet (« Load Explosive Shot »,
  lancer d'un piège, pose d'un totem, étendard), sans dégâts ; le calcul prend l'effet de la même
  gemme qui frappe (munitions d'arbalète, pièges, totems, effigies, cris, étendards, Apocalypse…).
- Attaques dont le premier bloc de stats ne frappe pas (Rolling Slam, Frozen Locus, Spearfield) :
  premier bloc qui frappe.
- Dégâts secondaires (`genre: secondaire` : Seismic Cry, Radiance, Flamewalker, Midnight Zenith…) :
  ni sort ni attaque, ni dégâts ajoutés, ni niveaux « Spell Skills », seuls les mods généraux.
- Minions (Spectre, Companion, Raging Spirits…) : indice relatif, juste en % entre deux objets.
- Sans DPS (`sans_dps`, raison affichée) : auras, buffs, marques, malédictions, méta-gemmes,
  offrandes, et deux mécaniques à part (Herald of Ash sur l'overkill, Bloodmoon Crystals sur le
  saignement restant).

## Banc de simulation (Path of Building PoE 2)

`tools/simulation/` rejoue chaque gemme calculée dans Path of Building PoE 2 (sans interface) et
dans le moteur, puis compare coup moyen, chance de critique, cadence et DPS (tolérance 1 %, puis 3 %).
Cas : chaque gemme seule (niveau 20, perso niveau 90, ennemi sans résistance ni armure, arme du bon
type pour les attaques), avec trois objets rares, en deux armes à une main, et chaque support lié à
Fireball, Lightning Arrow (arc) et Boneshatter (masse à deux mains), soit 2 911 cas.

```
tools/simulation/preparer.sh          # LuaJIT ≥ 2460b3ff, lua-utf8, PoB PoE 2 à un commit fixé
tools/simulation/lancer.sh --donnees crates/poe2-core/data/simulation.json   # met la liste à jour
tools/simulation/lancer.sh --verifier crates/poe2-core/data/simulation.json  # CI
```

PoB PoE 2 utilise des extensions récentes de LuaJIT (`+=`, `?.`, `continue`) : il faut LuaJIT
upstream au commit 2460b3ff (20/07/2026) ou plus récent. La CI (`simulation-pob2.yml`) relance le
banc sur toute PR qui touche le moteur ou ses données.

Résultats (12/12/2026, PoB PoE 2 v0.25.0, données 1.0 ; refait le 14/12 avec PoB 0.25.0+5fcafad puis
0.26.0+3d6df1a et RePoE 1.0.0.2.8, toujours 215 concordantes ; le 16/12, PoB 0.26.0+bad4982 et RePoE 1.0.0.4.3 ; le 24/12, PoB v0.27.0+fe64d19 : 214 concordantes, voir plus bas) : 230 gemmes seules à moins de 3 %, 215
compétences concordantes dans tous leurs cas ; supports : 1 920 cas sur 1 974. Corrections tirées
du banc : dégâts cachés des bases d'armes, temps de recharge (tick serveur de 33 ms), arbalètes
(carreaux et rechargement), deux armes (alternance ou double coup, more de la compétence), bonus
critique plat, temps d'attaque ajouté par la compétence (1.0, `additionalAttackTime` de PoB), compatibilité des supports (types requis, exclus, ajoutés), niveaux, recharge,
vitesse de compétence et dégâts de mêlée des supports.

Écarts gardés, Augur suit le texte du jeu là où PoB ne l'applique pas : infusion du panneau d'Arc
(I-17), compétences 1.0 sans le drapeau « spell » dans PoB (Shard of Winter, Blazing Glare,
Bunkerbuster, Geyser : pas de Spell Damage), multiplicateur de Sandblast, supports dont PoB n'a
pas la stat (Brutality, Searing Flame III, Hyrri's Draw) ou qu'il conditionne (Combo Finisher,
Meginord's Pride, Zenith). Restent propres à PoB : cadences de touche (Ball Lightning, Icestorm,
Bonestorm), exposition, choc, cadavres, flacons de concoction, minions.

## Pas encore couvert

Mesure en jeu des ailments, saignement aggravé ou sur cible en mouvement, buildup (Electrocute, Freeze),
Spirit et réservations, blocage, Heavy Stun, effet de la déflexion sur les
dégâts, plancher de 1 dégât par instance après armure (poe2wiki),
tables de correspondance `stat_id` → stat interne. Un cas golden qui en
dépend se marque `statut: non_supporte`.

## Commandes

```
cargo test -p poe2-core                       # tout
cargo test -p poe2-core --test golden -- --nocapture   # rapport des cas golden
cargo test -p poe2-core --test formules -- --nocapture # rapport des cas de formule
AUGUR_RAPPORT_GOLDEN=rapport.md cargo test -p poe2-core --test golden   # rapport pour la CI
cargo run -p poe2-core --example trace -- tests/golden/moteur/sort-feu-nominal-001.yaml
```

### RePoE 1.0.1.2.2 avec PoB v0.27.0 (24/12/2026)

212 compétences concordantes. Cyclone (~28 % de dégâts de base en plus) et Fire Trap (160-449 % au lieu de
158-398 %) suivent les notes du patch 1.0.1 dans les données RePoE, alors que PoB v0.27.0 a encore les valeurs
1.0.0 : elles sortent de la liste en attendant PoB v0.28.0 (export des compétences 1.0.1), qui les y remet.

### PoB PoE 2 v0.27.0 (24/12/2026)

Banc refait sur PoB v0.27.0 (fe64d19) : 214 compétences concordantes (215 avant).

- **Canalisations à relâchement** : PoB lit désormais `channel_end_duration_as_%_of_use_time` ; le
  temps entre deux coups vaut ce pourcentage du temps d'utilisation (Snipe 133 %, Perfect Strike 35 %,
  Gathering Storm 85 %). Repris dans le moteur (`temps_coup` de `gemmes.json`, lu dans
  `Data/Skills/*.lua` de PoB par `extract_build_data.py`) : les trois concordent de nouveau.
- **Sortis de la liste** (PoB a changé, pas le moteur d'Augur) : Herald of Blood, Herald of the Royal Queen,
  Bonespear Field, Conduit of the Stormy Seas, Tempest of the Snowy Peaks et Forge of the Molten One n'ont
  plus de DPS dans PoB (drapeaux déduits des données du jeu, compétences déclenchées) ; Infernal Step
  (Sacrificial Flames, 3 par défaut), Graven Stakes et Grasp of Darkness sont désormais des compétences
  d'objet modélisées à part par PoB.
- **Entrés dans la liste** : Abyssal Pact, Arohongui's Bloodmoon, Blazing Glare, Bunkerbuster, Molten Effusion, Geyser,
  Shard of Winter, Spiritfire.
- **Récompenses de quête** : elles sont sur l'arbre (plus dans la page Config). Le moteur d'Augur lit
  l'option choisie des passifs à choix multiple (`<VariantOverride>`, tatouages) : `arbre.json` a une
  entrée « nœud:effet » par option.


### PoB PoE 2 v0.28.0 (24/12/2026, données du jeu 1.0.1)

Banc refait sur PoB v0.28.0 (e149e23) et RePoE 1.0.1.2.2 : 216 compétences concordantes (212 avec
PoB 0.27.0 sur les mêmes données). Cyclone et Fire Trap reviennent (PoB suit enfin le 1.0.1), Solar Orb
et Twister entrent. Repris de PoB dans le moteur :

- **Coups à intervalle fixe** (`hitTimeOverride`) : Geyser 0,15 s, Sand Disk 0,15 s, Voltaic Barrier
  0,25 s, Batwing Brume 0,33 s, Solar Orb 1,4 s, Twister 1 s… Le DPS des coups vaut coup × 1 / intervalle,
  pas coup × cadence (`intervalle_coups` de `gemmes.json`, lu dans `Data/Skills/*.lua` de PoB, seulement
  quand la stat est dans le premier jeu de stats).
- **Deux armes** : les deux armes frappent ensemble quand la compétence a
  `display_skill_hits_with_both_weapons_when_dual_wielding` (Cyclone, Eviscerate, Earthshatter…), plus
  quand elle a un « more » de dégâts à deux armes (Perforate, Haemorrhage alternent).
- **Banc** : les bâtons de combat sont le type `Quarterstaff` dans PoB 0.28.0 (`plan.py`).
