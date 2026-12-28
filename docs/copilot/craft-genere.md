# Craft généré depuis la cible (lot A : PoE 2)

Dans Copilot, carte « Écart actuel → cible », bloc « Craft généré depuis la cible » : on choisit un
emplacement, un départ, un niveau d'objet (facultatif) et un budget en Exalted. Augur génère l'objet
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
- Plan pour tout le build (lot B) et PoE 1 (lot D) : pas encore faits.
