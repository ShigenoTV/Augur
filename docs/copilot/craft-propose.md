# Craft proposé selon budget (PoE 2 : lot 1 avec cible, lot 2 sans cible)

Dans Copilot, carte « Écart actuel → cible » : on choisit un emplacement et un budget en
Exalted. Augur part de l'objet porté (personnage actuel) et vise l'objet du même
emplacement dans le personnage cible. Code : `crates/poe2-core/src/forge/proposition.rs`,
commande `propose_craft`, interface `apps/desktop/src/index/CraftProposal.tsx`.

## Calcul

1. Les mods de l'objet porté et ceux de la cible sont rapprochés du pool Forge de la base
   portée (texte sans nombres, puis palier dont la plage contient la valeur).
2. Palier visé pour un mod de la cible : le plus faible qui donne encore 90 % de sa valeur
   (même seuil que l'écart), sinon le meilleur permis par le niveau d'objet.
3. Candidats : chaque mod manquant ou plus faible seul, puis deux par deux. L'objectif Forge
   garde les mods déjà atteints et les mods plus faibles non visés à leur palier actuel.
4. Plan optimal du solveur depuis l'objet porté (copie avancée reconstruite) : coût moyen,
   chance de finir dans le budget (simulation du plan).
5. Gain : DPS et EHP recalculés par le moteur avec l'objet obtenu (borne basse du palier
   visé). Défenses locales des pièces d'armure recalculées (base, plat, increased, qualité).
   1 % de DPS vaut 1 % d'EHP, comme la recherche d'upgrades.
6. Classement par gain espéré (chance × gain), puis nombre de mods, puis coût. Moins d'une
   chance sur deux de finir dans le budget : écarté. Trois crafts au plus.

« Suivre dans la Forge » lance le plan tel quel (historique + overlay Ctrl+Alt+C).
« Ou acheter » ouvre la recherche de l'objet cible (même chose qu'Alt+U vers la cible).

## Sans personnage cible (lot 2)

Carte « Craft proposé selon budget, sans cible » de Copilot (PoE 2), visible dès que le personnage
actuel est importé. La liste donne les objets portés normaux, magiques ou rares, non corrompus, dont
la base est dans la Forge (commande `get_craft_slots`). Code : `proposer_sans_cible` dans
`proposition.rs`, `propose_craft` avec `target: false`, `CraftProposalFree`.

1. Chaque mod porté est retiré à tour de rôle : ce qu'il rapporte (DPS + EHP, moteur d'Augur). Un mod
   qui rapporte au moins 0,1 % est gardé par le plan (comme un fracturé) ; les autres peuvent céder
   leur place.
2. Chaque famille de mods de la base (tirable par une monnaie normale, permise par le niveau
   d'objet) est essayée au palier qui donne 90 % du meilleur : gain mesuré par le moteur, avec
   l'objet tel qu'il serait après le craft (mod du même groupe remplacé ; côté plein : le mod porté
   le moins utile de ce côté cède sa place, jamais un mod gardé).
3. Les 5 familles les plus rentables sont planifiées seules, à ce palier et au palier « petit
   budget » (60 % du meilleur), puis deux par deux au palier petit budget : 20 plans au plus.
4. Même classement et même seuil (une chance sur deux dans le budget) qu'avec une cible.

« Ou acheter » ouvre la recherche d'upgrades de l'emplacement (mêmes poids qu'Alt+U), avec le budget
saisi comme prix maximal.

## Dans l'overlay (lot 4)

Sous la ligne « vers la cible » de l'overlay (objet copié avec Ctrl+Alt+C, cible importée, objet de
la cible pas encore atteint) : « Crafts proposés selon budget », budget en exalts, chaos ou divines ([monnaie des budgets](monnaie-budget.md)), retenu d'une
fois sur l'autre. Même calcul, mais depuis l'objet copié et non l'objet porté (commande
`propose_craft_copied`, `proposer_copie`) : le plan repart de la copie telle quelle, l'objet obtenu
(copie réécrite au format PoB, `objet_pob_copie`) est comparé par le moteur à l'objet porté.
« Suivre » (`follow_proposed_craft`) fait du plan le plan suivi de la Forge : la copie suivante de
l'objet affiche l'étape conseillée et le bilan de l'essai (essais enchaînés). Même chose en PoE 1.

## Limites connues

- Calcul de quelques secondes : un plan par candidat (jusqu'à 21), en parallèle, avec 1 000 crafts
  simulés chacun au lieu de 4 000 dans la Forge.
- Les Rares ne sont pas cotés : la perte possible de l'objet s'affiche en alerte, pas en prix.
- Mods non reconnus de l'objet porté : comptés comme des mods sans intérêt.
- Mods fracturés : repérés par la balise `{fractured}` de l'export PoB.
- Sans cible : un mod porté non reconnu compte selon ce que le moteur lui fait rapporter ; les mods
  que le moteur ne traduit pas encore valent zéro (gain approximatif).
- L'overlay ne propose que des crafts vers la cible (pas de mode sans cible).
- PoE 1 : voir [craft-propose-poe1.md](craft-propose-poe1.md).
