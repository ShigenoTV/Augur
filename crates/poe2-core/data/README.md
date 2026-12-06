# Données embarquées par `poe2-core`

Générées par des scripts de `tools/gamedata/`, jamais modifiées à la main.

| Fichier | Contenu | Source |
|---|---|---|
| `gemmes.json` | Chaque sort à dégâts par niveau (dégâts par type, chaînes, temps d'incantation, critique, tags d'élément ; infusion d'Arc) ; Lightning Bolt et Arc marqués vérifiés en jeu ; chaque attaque (efficacité par niveau, vitesse, conversion) ; dégâts dans le temps par seconde ; effets propres de la gemme sur les ailments (chance de poison ou de saignement, Flammability, magnitude, durée) ; gemmes de minions (dégâts d'un monstre allié de niveau 2 × niveau de gemme, table de Path of Building PoE 2 `src/Data/Misc.lua`, licence MIT) ; bases d'armes (dégâts, temps d'attaque, critique) ; texte des effets de chaque support | RePoE PoE 2, `skills.json` et `base_items.json` (https://repoe-fork.github.io/poe2/) |
| `forge.json.gz` | Forge (`poe2-core::forge::atelier`) : mods d'objets tirables et mods garantis par les Essences, bases, relevé de poids de mods poe2db complété par Craft of Exile, et mod garanti de chaque Essence par classe (Craft of Exile) | RePoE PoE 2 (`mods.json`, `base_items.json`) ; **poids : PoE2DB / Krakenbul, CC BY-NC-SA 3.0**, complément Craft of Exile (voir ci-dessous) |
| `forge-poe1.json.gz` | Forge PoE 1 (`poe2-core::poe1::forge`) : classes d'équipement et leurs influences, bases publiées (avec implicites), préfixes et suffixes avec leurs **vrais poids de génération** (tables du jeu), mods garantis et règles d'usage des Essences | RePoE PoE 1 (`mods.json`, `base_items.json`, `essences.json`, `item_classes.json`, https://repoe-fork.github.io/), généré par `tools/gamedata/forge_poe1_data.py` |
| `equivalences-poe1.json` | Forge PoE 1, changement d'élément Harvest : mods de même tier d'un élément à l'autre (feu, froid, foudre ; listes alignées) | Craft of Exile, `coedata.mods.equivalencies` ; régénéré par `node tools/gamedata/equivalences_poe1.js` |
| `elevations-poe1.json` | Forge PoE 1, Orb of Dominance : mod d'influence → mod élevé (« …Maven ») | Craft of Exile, `coedata.mods.elevations` ; régénéré par `node tools/gamedata/elevations_poe1.js` (puis `forge_poe1_data.py`) |
| `trade-stats.json` | « Crafter ou acheter » de Forge (`poe2-core::forge::achat`) : identifiants de stats du site de trade (`explicit.stat_…`) de chaque ligne de mod de `forge.json.gz` | Exiled Exchange 2, `renderer/public/data/en/stats.ndjson` (https://github.com/Kvan7/Exiled-Exchange-2), licence MIT |
| `trade-stats-poe1.json` | « Crafter ou acheter » de la Forge PoE 1 (`poe2-core::poe1::forge::achat`) : identifiants de stats du site de trade de PoE 1 de chaque ligne de mod de `forge-poe1.json.gz` | Path of Building Community (PoE 1), `src/Data/TradeSiteStats.lua` (https://github.com/PathOfBuildingCommunity/PathOfBuilding), licence MIT ; régénéré par `tools/gamedata/trade_stats_poe1.py` |
| `echange.json` | Échange de devises officiel de PoE 2 (`poe2-core::echange`) : chemin interne de chaque objet échangeable -> nom anglais, page et identifiant courts (`exalted`, `divine`…) | RePoE PoE 2 `base_items.json` ; identifiants repris des pages d'échange de poe.ninja ; généré par `tools/gamedata/echange_data.py` (complété par `mise_a_jour.py`) |
| `arbre.json` | Texte des stats de chaque passif, version d'arbre `0_5` | Path of Building Community PoE 2, `src/TreeData/0_5/tree.json` |

Régénérer après un patch du jeu, en une commande (depuis la racine du dépôt) :

```sh
python tools/gamedata/mise_a_jour.py --essai   # rapport des différences seulement
python tools/gamedata/mise_a_jour.py           # met à jour les trois fichiers
python tools/gamedata/mise_a_jour.py --coe     # + poids et Essences Craft of Exile
```

La commande télécharge RePoE et la dernière version d'arbre de Path of Building (`--arbre 1_0` pour en
forcer une), régénère `gemmes.json`, `arbre.json`, `forge.json.gz` puis `trade-stats.json` avec les outils de
`tools/gamedata/`,
puis écrit un rapport Markdown des ajouts, retraits et changements (`var/mise-a-jour/rapport-AAAA-MM-JJ.md`) :
sorts, supports, armes, passifs, mods, bases, Essences et poids, avec les points d'attention (sort vérifié en
jeu modifié, nouvelle version d'arbre, mods sans poids). Rien n'est écrit si une étape échoue. `--poe2db`
refait aussi le relevé poe2db (lent : une page toutes les 6 s) ; `--depuis DOSSIER` repart de sources déjà
téléchargées. Le workflow manuel « Mise à jour des données » fait la même chose sur GitHub et dépose le
rapport et les fichiers en artefact. Détail : [docs/data/donnees-de-jeu.md](../../../docs/data/donnees-de-jeu.md).

Régénérer `trade-stats.json` seul (après `forge.json.gz` ; la commande ci-dessus le fait déjà) :

```sh
curl -sSLO https://raw.githubusercontent.com/Kvan7/Exiled-Exchange-2/master/renderer/public/data/en/stats.ndjson
python tools/gamedata/trade_stats.py --forge crates/poe2-core/data/forge.json.gz \
    --stats stats.ndjson --out crates/poe2-core/data/trade-stats.json
```

Un test Rust (`forge::achat`) échoue si une ligne de mod de Forge n'est ni reliée ni listée dans `sans_stat`.

## Attribution

Les poids de mods de `forge.json.gz` ne sont **pas** sous la licence du reste du dépôt : ce sont les
estimations de **Krakenbul** (Discord *Prohibited Library*), publiées par **PoE2DB**
(https://poe2db.tw/us/weightings), sous licence Creative Commons BY-NC-SA 3.0
(https://creativecommons.org/licenses/by-nc-sa/3.0/). Pas d'utilisation commerciale ; une version modifiée se
partage sous la même licence. Détail et modifications :
[`tools/theorycraft/donnees/LICENCE-poids-poe2db.md`](../../../tools/theorycraft/donnees/LICENCE-poids-poe2db.md).
L'appli n'affiche pas les sources (choix de Max, 08/11/2026) : l'attribution est dans le dépôt.

Les poids des mods que PoE2DB n'a pas mesurés viennent de **Craft of Exile**
(https://www.craftofexile.com/?game=poe2, mêmes estimations de Krakenbul), données tierces copiées avec leur
attribution : [`tools/theorycraft/donnees/LICENCE-poids-coe.md`](../../../tools/theorycraft/donnees/LICENCE-poids-coe.md).
La liste des Essences et de leur mod garanti par classe vient de la même source (même fichier d'attribution).

Les données de `forge-poe1.json.gz` sont extraites des fichiers de Path of Exile 1 par RePoE
(https://repoe-fork.github.io/) ; aucun relevé tiers de poids n'est nécessaire pour PoE 1. Les règles de tirage
(nombre de mods d'un objet refait) ont été vérifiées dans le code de Craft of Exile (voir `docs/forge/poe1.md`),
sans en copier de données. Régénérer : `python tools/gamedata/forge_poe1_data.py`.

Les identifiants de stats du site de trade de `trade-stats.json` viennent du projet Exiled Exchange 2
(© Alexander Drozdov et contributeurs), distribué sous licence MIT.

Les données de l'arbre passif viennent du projet Path of Building Community
(PoE 2), distribué sous licence MIT (texte complet ci-dessous) :

```
Copyright (c) 2016 David Gowor

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

Les textes des passifs et des gemmes sont ceux du jeu Path of Exile 2, propriété de
Grinding Gear Games.
