# Kit « mise à jour patch 1.0 »

Procédure pour remettre Augur d'aplomb après le méga patch de la 1.0 (notes vers le 4 décembre 2026,
sortie le 11 décembre 2026), sans rien oublier et sans afficher de chiffre faux entre-temps. Elle s'appuie
sur la commande unique de [mise à jour des données](donnees-de-jeu.md#mise-à-jour-après-un-patch-commande-unique).

Règles qui ne changent pas :

- jamais de poids de mod inventé : un mod sans poids reste « probabilité indisponible » ;
- aucune source n'est affichée dans l'appli, l'attribution reste dans la doc ;
- rien n'est fusionné ni publié sans le feu vert de Max.

## Les outils du kit

| Outil | Ce qu'il fait |
|---|---|
| `python tools/gamedata/mise_a_jour.py --essai` | Télécharge RePoE et l'arbre PoB, régénère tout dans un dossier temporaire et écrit le rapport des différences, sans toucher au dépôt. |
| `python tools/gamedata/mise_a_jour.py [--arbre 1_0] [--coe]` | Même chose, puis remplace les fichiers de données du dépôt. |
| Workflow GitHub « Mise à jour des données » | La même commande sur GitHub : rapport dans le résumé du run, fichiers en artefact (ne pousse rien). |
| `python tools/gamedata/controle_monnaies.py [--ligue "…"]` | Compare les monnaies, Omens, os, Essences et Alloys de Forge aux pages de poe.ninja pour une ligue (la ligue courante par défaut) : monnaies de Forge sans cote (identifiant renommé, objet disparu) et nouveaux objets cotés que Forge ne connaît pas. Les objets déjà relus et écartés sont dans `tools/gamedata/monnaies-hors-forge.json` (`--referencer` la régénère). Aussi lancé par le workflow « Mise à jour des données ». |
| `python tools/gamedata/cas_mesures.py [--version 1.0.0.1]` | Liste les cas golden mesurés en jeu sur une version plus ancienne que les données : ce sont les mesures à refaire. La CI affiche les mêmes avertissements (sans échouer). |
| `python tools/theorycraft/coe_controle.py` | Contrôle que nos pools de mods et ceux de Craft of Exile coïncident (après un nouveau relevé de poids). |

Chaque fichier de données note maintenant sa version : `repoe_version` dans `gemmes.json` (sorts) et
`forge.json.gz` (mods, bases), `version` dans `arbre.json`, dates de relevé des poids dans `forge.json.gz`.
Le rapport les affiche en tête.

### Ce que le rapport signale tout seul

- un sort vérifié en jeu (Arc, Lightning Bolt) modifié ou retiré ;
- une nouvelle version d'arbre (import des codes PoB à vérifier) ;
- les cas golden mesurés sur une version majeure plus ancienne (0.5 → 1.0) : à re-mesurer ;
- les nouveaux mods sans poids, sans texte (le parseur ne les reconnaîtrait pas) ou sans stat de trade ;
- un mod retiré encore visé par une Essence (la commande s'arrête alors avant d'écrire quoi que ce soit).

Si une étape échoue (format RePoE changé, par exemple), la commande s'arrête avec le message de l'outil et
aucun fichier du dépôt n'est modifié.

## Répétition générale du 18 novembre 2026

La commande a été lancée sur le dernier export RePoE (0.5.5.10). Elle a trouvé une vraie panne : depuis
0.5.5.10, RePoE ne remplit plus le texte des mods (`text` vide dans `mods.min.json`). Sans correction, les
1 742 mods de Forge auraient perdu leur texte et les 257 stats de trade auraient disparu.

Correction : `tools/gamedata/traduction_stats.py` reconstruit le texte depuis les traductions de stats du
jeu (`stat_translations/stat_descriptions.min.json` de RePoE), comme le faisait RePoE. Sur les 1 742 mods de
Forge qui avaient un texte, les 1 742 textes reconstruits sont identiques à l'ancien champ. Garde-fou :
l'import s'arrête si plus de 5 % des mods n'ont pas de texte.

Après correction, les données régénérées depuis RePoE 0.5.5.10 sont identiques au contenu précédent (seules
les versions notées changent). Elles sont embarquées.

## Calendrier

### D'ici fin novembre : préparation

- [x] Répétition générale (ci-dessus).
- [ ] Relancer `mise_a_jour.py --essai` une fois par semaine (la vérif RePoE du samedi signale déjà les
      nouvelles versions) pour repérer tôt un nouveau changement de format.
- [ ] Préparer la session de mesures 1.0 avec Max (fiche plus bas).

### 4-5 décembre : notes du patch

- [ ] Lire les notes du méga patch (la veille du jeudi tombe le 3, la veille du patch : prévoir un passage
      exceptionnel) et remplir le tableau d'impact dans `/mnt/project-files/veille/` :

| Module | Ce qui peut casser | Où regarder |
|---|---|---|
| Copilot | Sorts rééquilibrés (Arc, Lightning Bolt, Spell Totem, Zenith), pénalité de résistance, qualité de l'ES | `gemmes.json`, `tests/golden/archetype/` |
| Copilot | Nouvel arbre passif, format des codes PoB | `arbre.json`, import PoB |
| Forge | Mods, bases, Essences, règles des monnaies et des Omens, paliers Greater / Perfect | `forge.json.gz`, `crates/poe2-core/src/forge/catalogue.rs` |
| Forge | Nouvelles monnaies sans prix | `crates/poe2-core/src/forge/prix.rs`, poe.ninja |
| Ledger | Nouvelles zones, format des lignes de `Client.txt` | `crates/poe2-core/src/ledger/zones.rs` |
| Parseur | Texte des objets copiés (Ctrl+C / Ctrl+Alt+C) | `crates/poe2-core/src/parser/` |

### 11-13 décembre : sortie

1. Dès que RePoE publie l'export 1.0 (souvent 1 à 3 jours après la sortie) :
   `python tools/gamedata/mise_a_jour.py --essai`, lire le rapport, puis sans `--essai`.
   Si Path of Building a publié l'arbre `1_0`, il est pris automatiquement (sinon `--arbre 1_0` plus tard).
2. `cargo test -p poe2-core` et `python -m pytest -q tools/gamedata/tests` : tout doit passer.
   Les cas mesurés en 0.5 passent encore (ils testent les formules), mais `cas_mesures.py` les liste : ils
   attendent la fiche de mesures.
3. PR de données avec le rapport en description, puis release sur le « go » de Max.
4. Prix : choisir la nouvelle ligue dans Réglages, puis `python tools/gamedata/controle_monnaies.py
   --ligue "<nouvelle ligue>"` (pages vides les premières heures : relancer le lendemain). Chaque
   nouvelle monnaie signalée est soit à modéliser dans Forge (proposé à Max), soit à écarter avec
   `--referencer` une fois le rapport relu.
5. Ledger : une vraie session de 2 ou 3 maps pour vérifier le classement des zones.
6. Parseur : Max envoie quelques objets 1.0 copiés par Ctrl+C et Ctrl+Alt+C (via la session de mesures).

### Plan B : RePoE tarde à publier l'export 1.0

`tools/gamedata/plan_b_repoe.sh` fait tourner RePoE nous-mêmes : il lit les fichiers du jeu sur le
serveur de patch de GGG (pas besoin du jeu installé ni du PC de Max), puis prépare un dossier pour
`mise_a_jour.py --depuis` et écrit le rapport. Environ 5 minutes.

1. `tools/gamedata/plan_b_repoe.sh --version 1.0.0.1` (la version du serveur de patch s'affiche).
2. Lire le rapport (`rapport-plan-b.md` dans le dossier de travail).
3. Si le rapport est bon : `python tools/gamedata/mise_a_jour.py --depuis <travail>/sources --repoe-version 1.0.0.1`,
   puis la suite habituelle (tests, PR de données, release sur le « go » de Max).

Essai du 22 novembre 2026 sur le jeu 0.5.5.10 : fichiers identiques à l'octet près à l'export publié,
rapport sans aucune différence. Limite : si la 1.0 change le format des tables, PyPoE doit d'abord
être mis à jour par repoe-fork ; on ne gagne alors du temps que s'il l'est avant l'export publié.
Quand l'export publié arrive, refaire la mise à jour normale pour repartir de la source officielle.

**Jeu réel du 11 décembre 2026 (sortie de la 1.0, jeu 1.0.0.1).** RePoE et ggpk.exposed étaient encore en
0.5.5.10, et la description des tables de repoe-fork/PyPoE datait de la 0.5 (« row size 56 vs real size
44 »). `tools/gamedata/plan_b_retouches.py` (appelé par le script) a levé la limite :

- description des tables régénérée depuis poe-tool-dev/dat-schema (mis à jour pour 1.0.0.1 le jour même),
  avec les anciens noms de colonnes en alias (ceux de la fork, et ceux des colonnes seulement renommées) ;
- marqueurs de traduction nouveaux en 1.0 gardés en valeur brute ; quelques valeurs inconnues de RePoE
  acceptées (domaines de mods, type de recharge, flacons sans BuffDefinition) ;
- texte des mods non calculé par RePoE (Augur le reconstruit, `traduction_stats.py`) : c'était l'étape la
  plus lente, plus de 30 minutes en 1.0.

Contrôle : Arc niveau 20 = 31-585 et infusion 100 % more, comme dans les notes officielles de GGG.
Export complet en 5 minutes environ. Path of Building 2 (v0.25.0) ne publie plus l'arbre `1_0` qu'en
`tree.lua` : `mise_a_jour.py` le lit avec `arbre_lua.py` quand `tree.json` manque (contrôle sur l'arbre
0_5 : stats des 4 496 passifs identiques à celles du JSON).

Poids : poe2db et Craft of Exile étaient encore en 0.5, donc 185 nouveaux mods sans poids. Décision de Max
(11/12) : la Forge garde toutes les bases ; ces mods sont écartés du calcul et le panneau affiche « coût
approximatif » jusqu'au relevé des poids 1.0.

### 12-20 décembre : après stabilisation

- [ ] Poids : nouveau relevé quand poe2db et Craft of Exile ont mis à jour
      (`mise_a_jour.py --coe`, puis `--poe2db`, lent), puis `coe_controle.py`.
- [ ] Règles des monnaies : relire l'émulateur de Craft of Exile comme le 8 novembre.
- [ ] Fiche de mesures 1.0 avec Max (ci-dessous), puis passer les cas golden en `patch: "1.0…"`.

## Fiche de mesures 1.0 (20 à 30 minutes en jeu)

À faire avec la **session de mesures** de l'overlay ouverte (fenêtre principale > Session de mesures >
Démarrer), pour que les objets copiés et les codes PoB soient enregistrés. Les panneaux du personnage et des
compétences ne sont pas lisibles par l'overlay : une capture d'écran suffit.

| Priorité | Mesure | Cas golden concernés |
|---|---|---|
| 1 | Panneau d'information d'Arc (DPS, coup moyen, critique, cadence), avec puis sans Urgent Totems III, avec puis sans Zenith II, mana plein et mana bas | `arc-panneau-mesure.yaml` (7 cas) |
| 2 | Résistances feu et chaos du panneau, avec le code PoB du moment (pénalité de fin de campagne, toujours −60 % ?) | `resistance-feu-mesuree.yaml`, `resistance-chaos-mesuree.yaml` |
| 3 | Energy Shield de 4 objets (casque, torse, gants, bottes) : Ctrl+Alt+C sur chaque objet et valeur affichée | `es-objets-mesures.yaml` (4 cas) |
| 4 | Nombre de chaînes d'Arc aux niveaux 22 et 32, et avec Dominus' Grasp | `arc-chaines-mesurees.yaml` (3 cas) |
| 5 | Un ailment (ignite) sur le panneau, si le temps le permet | à créer |

Les inconnues I-09, I-10, I-11 et I-15 du [registre](../theorycraft/registre-des-inconnues.md) restent
secondaires ; I-17 seulement si une source d'infusion apparaît.

## Idées pas encore lancées (à valider par Max)

- Alerte dans l'appli quand le parseur ou Forge voit beaucoup de mods ou de sorts inconnus : « données
  d'avant la 1.0, mise à jour en cours » au lieu d'un chiffre faux.
- Version des données affichée dans la barre latérale.
