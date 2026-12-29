# Répartir un budget sur l'équipement (lot 1 : PoE 2, sans cible)

Dans Copilot, carte « Répartir un budget sur l'équipement » (sous « Craft proposé selon budget, sans
cible ») : un budget global, en exalts, chaos ou divines (converti au cours du marché de la table de
prix ; l'option divines est grisée tant que ce cours est inconnu). Augur dit quoi crafter sur chaque
objet porté pour le meilleur gain total. Code : `crates/poe2-core/src/forge/repartition.rs`
(`repartir`, `sac_a_dos`), commande `split_gear_budget`, interface
`apps/desktop/src/index/GearBudget.tsx`.

## Calcul

1. Chaque objet porté que la Forge sait reprendre (normal, magique ou rare, non corrompu, base
   connue ; comme `get_craft_slots`) passe dans le [craft proposé sans cible](craft-propose.md) :
   les familles de mods de la base les plus rentables, seules ou par deux, un plan de Forge chacune.
   Ici, **tous** les crafts qui ont au moins une chance sur deux de finir dans le budget global et
   un gain positif sont gardés (`proposition::options_sans_cible`), pas seulement les trois premiers.
2. Augur choisit au plus un craft par objet : la somme des gains (DPS + EHP, 1 % de DPS = 1 % d'EHP)
   est la plus haute possible, la somme des coûts moyens ne dépasse pas le budget. C'est un sac à
   dos à choix multiples, résolu exactement (programmation dynamique sur le budget découpé en
   2 000 parts, coûts arrondis vers le haut : le total ne dépasse jamais le budget). À gain égal, la
   combinaison la moins chère gagne.
3. Une pièce peut donc recevoir un craft moins cher que son meilleur, pour en financer un autre :
   la ligne « Avec plus de budget » montre le meilleur craft de la pièce seule. Une pièce sans craft
   retenu dit pourquoi (rien à gagner, base inconnue…) ou que le budget rapporte plus ailleurs.

Pour chaque pièce : coût moyen, neuf fois sur dix au plus, gain (DPS, EHP), risque d'abîmer,
« Suivre dans la Forge » (plan Forge tel quel, overlay Ctrl+Alt+C) et « Ou acheter » (recherche
d'upgrades Alt+U de l'emplacement, prix maximal = la part de la pièce, sinon le reste du budget).
En tête : coût et gain de la répartition, et ce que coûterait le meilleur craft de chaque pièce.

Avancement et arrêt partagés avec le plan du build (`get_build_craft_progress`,
`cancel_build_craft`).

## Limites connues

- Une à quelques minutes : une quinzaine de plans de Forge par objet porté (environ 15-20 s par
  objet sur 4 cœurs en release).
- Gain total approximatif : la somme des gains de chaque pièce, recalculés chacun seul par le moteur.
- L'achat n'est pas chiffré (les Rares ne sont pas cotés) : « Ou acheter » ouvre seulement le trade.
- Les emplacements vides et les uniques ne sont pas repris (sans cible, rien ne dit quoi y mettre) ;
  avec un personnage cible, voir le [plan de craft du build](craft-genere.md).

## Lots suivants (proposés)

- Lot 2 : achat chiffré (cote trade de l'upgrade, aux limites GGG) mis en balance avec le craft.
- Lot 3 : PoE 1 (gain par Path of Building PoE 1, coûts en Chaos).
- Lot 4 : la même répartition optimale dans le plan de craft du build (avec cible), au lieu du
  remplissage dans l'ordre.
