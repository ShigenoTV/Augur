# Craft proposé selon budget en PoE 1 (lots 3 et 4)

Même carte que pour PoE 2 ([craft-propose.md](craft-propose.md)), dans Copilot en mode POE 1 :
on choisit un emplacement et un budget (en Chaos ou en Divine, au choix à côté du champ : [monnaie des budgets](monnaie-budget.md)). Augur part de l'objet porté (personnage actuel) et vise l'objet du même emplacement dans
le personnage cible. Code : `crates/poe2-core/src/poe1/forge/proposition.rs`, commande
`propose_craft_poe1`, interface `apps/desktop/src/index/CraftProposalPoe1.tsx`.

## Calcul

1. Base de la Forge PoE 1 retrouvée par son nom (entre bases homonymes, par les implicites),
   influence lue sur l'objet porté (lignes « Shaper Item »… de l'export PoB).
2. Mods de l'objet porté et de la cible rapprochés du pool de la base (texte sans nombres, puis
   tier dont la plage contient la valeur), comme pour PoE 2.
3. Tier visé : le plus faible qui donne encore 90 % de la valeur de la cible, parmi les tiers
   tirés au hasard (les tiers d'Essence et d'établi partagent la numérotation sans être tirés :
   ils ne servent que pour un mod qui n'existe pas autrement).
4. Candidats : chaque mod manquant ou plus faible seul, puis deux par deux, avec les mods déjà
   atteints et les mods plus faibles non visés gardés à leur tier actuel.
5. Plan conseillé de la Forge PoE 1 depuis l'objet porté (copie avancée reconstruite, mods
   fracturés et d'établi compris), aux prix poe.ninja du moment : coût moyen en Chaos, chance de
   finir dans le budget lue sur la simulation du plan.
6. Gain : l'objet obtenu (borne basse des tiers visés) est essayé à l'emplacement par Path of
   Building PoE 1 embarqué ; 1 % de DPS vaut 1 % d'EHP.
7. Classement par gain espéré (chance × gain), puis nombre de mods, puis coût. Moins d'une chance
   sur deux de finir dans le budget : écarté. Trois crafts au plus.

« Suivre dans la Forge » calcule le plan dans la Forge PoE 1 (historique) et le suit : Ctrl+Alt+C
en jeu donne l'étape suivante dans l'overlay. « Ou acheter » ouvre la recherche de l'objet cible.

## Dans l'overlay (lot 4)

Sous la ligne « vers la cible » de l'overlay PoE 1 (objet copié avec Ctrl+Alt+C, cible importée,
objet de la cible pas encore atteint) : « Crafts proposés selon budget ». Même calcul, mais depuis
l'objet copié et non l'objet porté (commande `propose_craft_copied_poe1`) : le plan repart de la
copie telle quelle, l'objet obtenu est réécrit au format PoB et comparé par PoB à l'objet porté.
Le budget saisi est retenu pour la fois suivante. « Suivre » calcule et suit le plan dans la Forge
PoE 1 (`follow_proposed_craft_poe1`) : la copie suivante de l'objet affiche l'étape conseillée et
le bilan de l'essai (essais enchaînés).

## Limites connues

- Quelques secondes : un plan par candidat (jusqu'à 21, en parallèle), puis un essai PoB par
  candidat, à la suite (un seul PoB).
- Un mod d'établi de l'objet porté compte comme une place prise de son côté (un metamod est
  reconnu par le plan).
- Les Rares ne sont pas cotés : le risque d'abîmer l'objet s'affiche en alerte, pas en prix.
- Monnaies Eldritch et Memory Strands de l'objet porté ignorées.
