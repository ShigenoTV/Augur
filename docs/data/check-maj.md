# « Check maj » : vérifier les mises à jour des données et des sources

Quand Max écrit « Check maj », on vérifie tout ce dont dépendent les données d'Augur, on met à jour ce qui
a bougé et on corrige ce qui casse dans la même PR. Cette page est la liste complète. Les tâches planifiées
(vérif RePoE du samedi, veille du jeudi) en font une partie chaque semaine.

Règles :

- **fusion et release** : seulement sur « fusionne » / « go release » de Max. Deux exceptions : une mise à
  jour de Path of Building seule (fusion et publication dès la CI verte, règle du 09/12/2026) et un
  correctif de faille de sécurité ;
- une nouvelle version de RePoE (PoE 1 ou PoE 2) : corriger dans la même PR ce qu'elle casse (textes de
  mods, règles de la Forge, etc.) ;
- pour la 1.0, la référence reste les notes officielles de GGG ; on ne demande jamais de vérifier en jeu,
  on simule (banc PoB PoE 2, émulateur Craft of Exile) ;
- aucune source n'est affichée dans l'appli : l'attribution reste dans la doc et dans `tools/theorycraft/donnees/` ;
- une nouveauté hors du plan (nouveau composant de craft, nouvelle famille de mods) est **proposée à Max**,
  pas développée d'office.

## La liste

| # | Quoi | Comment | Version embarquée |
|---|---|---|---|
| 1 | RePoE PoE 2 | `https://repoe-fork.github.io/poe2/version.txt` | `repoe_version` de `crates/poe2-core/data/forge.json.gz` |
| 2 | RePoE PoE 1 | `https://repoe-fork.github.io/version.txt` | `repoe_version` de `crates/poe2-core/data/forge-poe1.json.gz` |
| 3 | PoB PoE 2 | tags `v0.x` et branche `dev` de PathOfBuildingCommunity/PathOfBuilding-PoE2 | `crates/pob-poe2/paquet/VERSION` |
| 4 | PoB PoE 1 | tags `v2.x` de PathOfBuildingCommunity/PathOfBuilding | `crates/pob-poe1/paquet/VERSION` |
| 5 | Arbre passif | dernière version de `src/GameVersions.lua` de PoB PoE 2 | `version` de `crates/poe2-core/data/arbre.json` |
| 6 | **Craft of Exile** | version des données de l'émulateur (`beta.craftofexile.com/?game=poe2`) | `version_donnees` de `tools/theorycraft/donnees/poids-coe.json` |
| 7 | **poe2db** | pages « Modifiers » de chaque classe (`poe2db.tw/us/<Classe>`) | `date_releve` de `tools/theorycraft/donnees/poids-poe2db.json` |
| 8 | Patch notes GGG | forums PoE 2 (2212) et PoE 1 (366) | `/mnt/project-files/veille/patch-notes-augur.md` |
| 9 | Sécurité | `npm audit`, alertes Dependabot, `cargo audit` | — |

### PoE 2 : données, Craft of Exile et poe2db en une commande

```bash
python tools/gamedata/mise_a_jour.py --coe --poe2db-controle   # --essai d'abord pour voir le rapport
```

La commande télécharge RePoE, l'arbre et les compétences de PoB (`dev`, ou `--pob-ref vX.Y.Z` pour lire
le même PoB que celui embarqué), les données de l'émulateur de
Craft of Exile, régénère `gemmes.json`, `arbre.json`, `forge.json.gz`, `trade-stats.json`, `poids-coe.json`,
`essences-coe.json` et `flux-coe.json` (résistances équivalentes des Fluxes), puis écrit le rapport `var/mise-a-jour/rapport-AAAA-MM-JJ.md`. Avec `--coe`, le
rapport se termine par le **contrôle des sources** (`tools/gamedata/controle_sources.py`) ;
`--poe2db-controle` y ajoute poe2db (59 pages, une toutes les 6 s, environ 6 minutes, arrêt net au
premier refus ; `--poe2db-cache DOSSIER` réutilise des pages déjà téléchargées). Le relevé poe2db embarqué
n'est pas modifié : on le refait (`--poe2db`) seulement si le contrôle montre que poe2db a publié des poids
nouveaux ou différents.

Le contrôle des sources compare ce qu'Augur embarque à Craft of Exile et à poe2db :

1. **poids** des mods par page de classe : poids différents, poids présents d'un seul côté (seulement pour
   les mods que la Forge peut tirer d'après RePoE), pages de l'émulateur qu'aucune base d'Augur ne lit ;
2. **mods** tirables connus d'un seul côté, et **familles de mods à part** de l'émulateur (mods
   « …Influence… », « Conquerors… » de la 1.0) avec le nombre géré par la Forge ;
3. **Essences et Alloys** : Essences absentes d'Augur, classes de l'émulateur non reliées à RePoE
   (`coe_essences.CLASSES`), cibles posées sur une classe sans base (le cas des boucliers séparés en
   trois classes à la 1.0) ;
4. **composants de craft** (monnaies, os, catalyseurs, Fluxes, Marking, Omens…) : ceux que la Forge ne
   gère pas et qui ne sont pas dans `tools/gamedata/composants-coe-vus.json` sont « nouveaux », à proposer
   à Max ; une fois sa décision prise, on l'ajoute à cette liste avec la raison ;
5. **poe2db** : poids publiés contre ceux d'Augur et ceux de Craft of Exile, mods sans équivalent RePoE.

Chaque écart va dans les points d'attention du rapport, que l'on joint à la PR.

### Pools de la Forge contre l'émulateur

Après un changement de poids ou de mods, contrôler les pools de toutes les bases :

```bash
POOLS=var/pools.jsonl cargo test -p poe2-core --release --test forge_controle_coe -- --ignored
python tools/theorycraft/coe_controle.py --data var/mise-a-jour/sources/coe-data.json \
    --langue var/mise-a-jour/sources/coe-english.json --pools var/pools.jsonl
```

Une nouveauté de craft se recoupe aussi avec l'émulateur (Playwright, `tools/theorycraft/coe_emulateur_poe2.js`).

### PoE 1

```bash
python tools/gamedata/mise_a_jour_poe1.py --essai
```

Craft of Exile publie aussi les données PoE 1 (`json/poe1/<version>/data.json`) ; les règles de la Forge
PoE 1 se recoupent avec l'émulateur (`tools/theorycraft/coe_emulateur.js`).

### Path of Building

- PoE 2 : `python tools/pob/paquet_pob_poe2.py --ref <tag ou commit>`, changer `POB2_COMMIT` dans
  `tools/simulation/preparer.sh`, puis `cargo test -p pob-poe2` et le banc de simulation
  (`tools/simulation/lancer.sh`, environ 10 minutes ; la CI le relance aussi). Sans nouvelle release, on prend
  la branche `dev` quand elle corrige des valeurs 1.0.
- PoE 1 : `python tools/pob/paquet_pob_poe1.py --ref vX.Y.Z` puis `cargo test -p pob-poe1`.

## Historique

- 16/12/2026 : Craft of Exile et poe2db ajoutés au check. Premier passage : RePoE PoE 2 1.0.0.4.3, Craft of
  Exile 1.0.0.1 (poids 1.0, dont le mod Minion des sceptres : les poids 0.5 reportés sont retirés), poe2db
  toujours en 0.5 (5 734 poids, tous identiques). Corrigé : Essences absentes des boucliers depuis la 1.0
  (Tower Shields, Crest Shields, Targes), Essences des talismans et des pièges, 48 mods de Désécration 1.0
  sans étiquette de liche écartés par la Forge. À proposer à Max : Fluxes, Recombinators, Marking,
  Preserved Vertebrae, mods « Conquerors ».
- 24/12/2026 : RePoE PoE 2 1.0.0.5.3 → 1.0.1.2.2 (patch 1.0.1 : 6 mods ajoutés dont les Bloodvials de boucliers/foyers
  et 2 mods d'Essence Sanguar, 85 mods modifiés dont les anneaux/amulettes revus, 29 bases dont 2 amulettes Enriched,
  Essence of the Sanguar et Bloodbound Essence, supports Toxic Residue et Scattered Fragments) ; RePoE PoE 1
  3.30.0.6 → 3.30.0.9.2 ; Craft of Exile 1.0.1.1. poe2db relu : pas encore à jour du 1.0.1 (poids identiques au
  relevé du 20/12). PoB PoE 2 v0.28.0 (arbre 1.0.1) sorti le même jour : traité dans la PR suivante, après RePoE 1.0.1.
  Corrigé : un mod voilé PoE 1 reformulé (« Gain # Rage on Hit with Axes or Swords ») relié à l'ancien texte du site
  de trade (`EQUIVALENCES` de `trade_stats_poe1.py`). Poids : poe2db n'ayant pas suivi le 1.0.1, les 41 poids dont
  les notes officielles confirment le changement (dégâts élémentaires/chaos des anneaux +50 %, régénération de vie
  des anneaux et amulettes −20 %) viennent de Craft of Exile (`MAJ_CONFIRMEES` de `coe_poids.py`, à retirer quand
  poe2db aura suivi) ; les 33 écarts de dagues sans mention dans les notes gardent poe2db. Rust 1.101 : nouveaux lints clippy corrigés (PR #268).
