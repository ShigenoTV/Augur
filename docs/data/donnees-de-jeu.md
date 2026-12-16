# Données de jeu : mods et bases d'objets

Tables extraites de l'export communautaire **RePoE** (https://repoe-fork.github.io/poe2/),
qui lit les fichiers du client. Elles alimentent le parseur (reconnaître un mod et ses
`stat_id`), le pricing et Forge (tirages pondérés). Elles sont embarquées dans l'application
(`crates/poe2-core/data/`) et livrées avec chaque version : pas de téléchargement séparé.

Outil : [`tools/gamedata/import_repoe.py`](../../tools/gamedata/import_repoe.py), repris
et adapté de l'importeur de poe2-craft-assistant (même auteur, 31/10/2026).

## Produire les tables

```bash
# 1. Télécharger depuis un navigateur ou une machine avec accès internet :
#    https://repoe-fork.github.io/poe2/mods.min.json
#    https://repoe-fork.github.io/poe2/base_items.min.json
# 2. Noter la version affichée dans le titre de la page (« RePoE - PoE2 version X.Y.Z.W »).
python tools/gamedata/import_repoe.py --mods mods.min.json --bases base_items.min.json \
    --out var/gamedata --repoe-version X.Y.Z.W
```

La sortie est déterministe (JSON canonique, sans date) : un patch qui ne touche pas aux
mods redonne exactement les mêmes fichiers, donc aucune différence dans le dépôt.

## Mise à jour après un patch (commande unique)

[`tools/gamedata/mise_a_jour.py`](../../tools/gamedata/mise_a_jour.py) enchaîne tout :

1. téléchargement de RePoE (`skills.json`, `base_items.json`, `mods.min.json`, `base_items.min.json`, version
   lue dans le titre du site) et de l'arbre de Path of Building PoE 2 (dernière version de
   `src/GameVersions.lua`, ou `--arbre X_Y`) ; sources gardées dans `var/mise-a-jour/sources/` avec
   `versions.json` ;
2. en option, poids et Essences : `--coe` (Craft of Exile, version lue sur le site) et `--poe2db` (relevé poe2db
   complet, lent) ;
3. `import_repoe.py`, `extract_build_data.py`, `forge_data.py` puis `trade_stats.py` (stats du site de trade,
   depuis le `stats.ndjson` d'Exiled Exchange 2), dans un dossier temporaire ;
4. rapport des différences entre les données du dépôt et les nouvelles, puis copie des fichiers modifiés
   (sauf avec `--essai`).

Le rapport (`var/mise-a-jour/rapport-AAAA-MM-JJ.md`) donne les versions avant/après, un tableau de comptes
(ajouts, retraits, changements) et le détail par élément : sorts (champs modifiés, dégâts au niveau 20),
supports et passifs (lignes ajoutées ou retirées), armes, mods de Forge, bases, Essences, poids par page.
Points d'attention : sort vérifié en jeu (Arc, Lightning Bolt) modifié, donc cas golden à rejouer ; nouvelle
version d'arbre ; nouveaux mods sans poids (probabilité indisponible, jamais de poids inventé) ; mod retiré
encore visé par une Essence. Si une étape échoue (format RePoE changé, Essence qui vise un mod disparu…), la
commande s'arrête avec le message de l'outil et ne touche à aucun fichier.

Texte des mods : depuis RePoE 0.5.5.10, `mods.min.json` ne donne plus le texte des mods. La commande télécharge
aussi `stat_translations/stat_descriptions.min.json` et `import_repoe.py --traductions` reconstruit le texte
(`traduction_stats.py`), à l'identique de l'ancien champ. L'import s'arrête si plus de 5 % des mods restent sans
texte. Chaque fichier note sa version RePoE (`repoe_version` dans `gemmes.json` et `forge.json.gz`).

Procédure complète pour le patch 1.0 (calendrier, cas à re-mesurer, fiche de mesures) :
[kit-patch-1.0.md](kit-patch-1.0.md).

Avec `--coe`, le rapport se termine par le contrôle des données contre Craft of Exile (et poe2db avec
`--poe2db-controle`) : liste complète du « Check maj » dans [check-maj.md](check-maj.md).

Sur GitHub, le workflow manuel « Mise à jour des données » lance la même commande, affiche le rapport dans le
résumé du run et dépose le rapport et les fichiers régénérés en artefact (il ne pousse rien).

## Tables

`tables/mods.json` : `{"schema": 1, "mods": [...]}`, un mod par **palier**, trié par `id`.

| Champ | Sens |
|---|---|
| `id` | identifiant du jeu (`IncreasedLife9`) |
| `nom` | nom du palier, celui de l'en-tête Ctrl+Alt+C (`Athlete's`) |
| `domaine` | `item` (équipement), `misc` (joyaux), `desecrated` (mods désacralisés) |
| `slot` | `prefix` ou `suffix` |
| `groupe`, `groupes` | groupe d'exclusion : deux mods du même groupe ne coexistent jamais |
| `type` | famille de paliers dans le groupe |
| `niveau` | niveau d'objet requis |
| `texte` | texte affiché avec plages, balises retirées (`+(120-149) to maximum Life`) |
| `stats` | `[{id, min, max}]` : clé vers les `stat_id` du moteur |
| `tags` | tags du mod (`life`, `fire`…) |
| `spawn` | poids par tag de base, **dans l'ordre** : le premier tag porté par la base fixe le poids |
| `essence_seulement` | mod obtenu uniquement par Essence |
| `tirable` | peut sortir d'un tirage classique (poids > 0 hors `default`, pas Essence) |

`tables/bases.json` : `{"schema": 1, "bases": [...]}`, une entrée par vraie base
d'équipement publiée (`id` = chemin Metadata, `nom`, `classe`, `tags`, `niveau_drop`,
`implicites` = ids de mods, `exigences`).

`tables/source.json` : provenance, version RePoE et comptages.

## Limites connues

- **Poids de spawn** : RePoE donne les poids du client. poe2-craft-assistant notait que le
  client met souvent un poids de 1 à tous les paliers ; les vrais poids sont estimés par la
  communauté (Craft of Exile / Prohibited Library). Ces estimations sont des données d'un
  tiers : **non reprises** dans ces tables. Forge prend ses poids dans le relevé poe2db
  (CC BY-NC-SA, voir [cadrage de Forge](../forge/cadrage.md)) ; Craft of Exile reste exclu.
- Les Talismans et Pièges, ajoutés à la main dans poe2-craft-assistant, ne sont pas dans
  la liste des classes tant que leur présence dans RePoE n'est pas vérifiée.
- Les mods d'objets uniques, de corruption et les implicites ne sont pas encore extraits.
- Le domaine `desecrated` et les champs utilisés sont ceux observés par poe2-craft-assistant ;
  l'outil échoue avec un message clair si le format RePoE change.
- Pas encore de données de gemmes (`skills.json` de RePoE est la source candidate).
