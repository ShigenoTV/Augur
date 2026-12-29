# Craft généré depuis la cible (lot A : PoE 2)

Dans Copilot, carte « Écart actuel → cible », bloc « Craft généré depuis la cible » : on choisit un
emplacement, un départ, un niveau d'objet (facultatif) et un budget (exalts, chaos ou divines, voir [monnaie des budgets](monnaie-budget.md)). Augur génère l'objet
de la cible en entier, au lieu d'ajouter un ou deux mods à l'objet porté comme le
[craft proposé selon budget](craft-propose.md). Code : `crates/poe2-core/src/forge/generation.rs`,
commandes `generate_craft` et `open_base_trade`, interface `apps/desktop/src/index/CraftGeneration.tsx`.

## Départ

- **Base de la cible** (par défaut) : une base neuve, la même que l'objet de la cible.
- **Autre base de la même classe** : la liste apparaît après un premier calcul (classe connue).
  Une base d'une autre classe est refusée.
- **Mon objet copié** : le dernier objet copié en jeu (Ctrl+Alt+C), d'où repart le plan. Son niveau
  d'objet est repris, et la première base n'est pas comptée dans le coût.

Niveau d'objet : celui saisi, sinon celui de l'objet copié ou de l'export, sinon 82 (signalé).
« Acheter la base » ouvre le site de trade sur la base choisie (objets normaux, niveau d'objet
au moins égal, non corrompus, du moins cher au plus cher). « Ou acheter l'objet » ouvre la recherche
de l'objet de la cible, comme Alt+U vers la cible.

## Calcul

1. Les mods de la cible sont rapprochés du pool Forge de la base, au palier le plus faible qui
   donne encore 90 % de leur valeur (règle de l'écart).
2. Contrôle de la cible (lot C) : dans l'ordre de l'objet, un mod est écarté s'il n'existe pas sur
   la base, s'il s'exclut avec un mod gardé (même groupe d'exclusion), ou s'il dépasse le nombre de
   préfixes ou de suffixes de la base. Un mod dont aucun palier permis par le niveau d'objet
   n'atteint 90 % est gardé au meilleur palier permis et marqué « plafonné ». Ce qui reste est la
   variante faisable la plus proche, et la carte dit « Cible irréaliste » avec les raisons.
3. Plan optimal du solveur de Forge pour l'objet complet : coût moyen (base neuve comprise),
   neuf fois sur dix au plus, chance de finir dans le budget (2 000 crafts simulés).
4. Si l'objet complet a moins d'une chance sur deux de finir dans le budget, Augur calcule aussi
   chaque version à un mod de moins et garde les trois meilleures qui tiennent dans le budget.
5. Gain (si un objet est porté à cet emplacement) : DPS et EHP recalculés par le moteur avec
   l'objet obtenu (implicites de la cible, mods à la borne basse du palier visé), 1 % de DPS valant
   1 % d'EHP.

« Suivre dans la Forge » lance le plan tel quel (historique + overlay Ctrl+Alt+C).

## Limites connues

- Calcul de 5 à 30 secondes selon le nombre de mods (objet complet, puis jusqu'à 6 versions allégées).
- Les Rares ne sont pas cotés : craft et achat ne se comparent pas en prix, d'où le bouton du trade.
- Base différente de l'objet porté : les défenses locales de l'objet porté servent au calcul, gain
  approximatif (signalé).
- Les mods écartés le sont dans l'ordre de l'objet de la cible, pas selon leur gain.
- PoE 1 : voir plus bas (lot D).

# Plan de craft du build (lot B : PoE 2)

Bloc « Plan de craft du build », sous le craft généré : un budget total (exalts, chaos ou divines, converti en Exalted au cours du marché), et Augur passe
sur chaque emplacement de la cible. Code : `crates/poe2-core/src/forge/plan_build.rs`, commandes
`plan_build_craft`, `get_build_craft_progress` (avancement, interrogé chaque seconde) et
`cancel_build_craft`, interface `apps/desktop/src/index/BuildCraftPlan.tsx`.

Pour chaque emplacement :

- objet atteint (même unique, ou tous les mods) : rien à faire ;
- unique : « Acheter l'unique », avec la recherche trade de l'objet cible ;
- sinon toutes les options, calculées avec le budget total : les crafts qui **améliorent l'objet
  porté** (tous ceux du [craft proposé selon budget](craft-propose.md) qui ont une chance sur deux
  de finir, pas seulement le premier) et **l'objet entier** depuis une base neuve (lot A), complet
  ou allégé d'un mod. Un emplacement vide n'a que la seconde voie.

Liste de courses (depuis le lot 4 de l'idée n°7, voir [répartir un budget](repartir-budget.md)) :
les emplacements vides d'abord, du moins cher au plus cher, chacun avec la première version qui
tient (complète, sinon allégée). Le reste du budget va à la meilleure combinaison des autres pièces,
au plus une option par pièce, pour le gain total le plus haut (sac à dos exact). Une pièce peut donc
prendre un craft moins cher pour en financer un autre ; une pièce non financée affiche son option
la plus rentable, « hors budget ». La meilleure option de l'autre voie reste affichée pour comparer.
« Tout crafter » additionne la meilleure option de chaque pièce. Le gain cumulé est la somme des
gains de chaque pièce : approximatif, les gains ne s'additionnent pas exactement.

Limites : une à quelques minutes (deux voies par emplacement, chacune plusieurs plans de Forge) ;
« Arrêter » finit l'emplacement en cours. Seule la base de la cible est essayée pour la voie
« crafter l'objet entier » (le choix de la base reste dans le bloc du lot A).

# PoE 1 (lot D)

Les deux blocs existent aussi en mode POE 1, dans la carte Écart de Copilot. Code :
`crates/poe2-core/src/poe1/forge/generation.rs` et `plan_build.rs`, commandes `generate_craft_poe1`,
`plan_build_craft_poe1`, `open_base_trade_poe1` (le plan partage l'avancement et l'arrêt de PoE 2).
Interface : les mêmes composants, avec `game="poe1"` (`apps/desktop/src/index/craftJeu.ts`).

Différences avec PoE 2 :

- coûts et budget en Chaos (ou Divine, selon la monnaie d'affichage) ; prix des monnaies de la cote
  du marché PoE 1 ;
- l'influence de l'objet de la cible est reprise si la base choisie la connaît ;
- tiers d'Essence et d'établi écartés (sans poids), comme dans le craft proposé PoE 1 ;
- gain par Path of Building PoE 1, objet par objet, seulement si un objet est porté ;
- base PoE 1 ouverte sur le site de trade PoE 1.
