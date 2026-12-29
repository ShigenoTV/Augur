# Répartir un budget sur l'équipement (PoE 2 et PoE 1, sans cible)

Dans Copilot, carte « Répartir un budget sur l'équipement » (sous « Craft proposé selon budget, sans
cible ») : un budget global, en exalts, chaos ou divines en PoE 2, en chaos ou divines en PoE 1 (converti au cours du marché de la table de
prix ; l'option divines est grisée tant que ce cours est inconnu). Augur dit quoi crafter sur chaque
objet porté pour le meilleur gain total. Code : `crates/poe2-core/src/forge/repartition.rs`
(`repartir`, `sac_a_dos`, `assembler`), `crates/poe2-core/src/poe1/forge/repartition.rs` (PoE 1),
commandes `split_gear_budget` et `split_gear_budget_poe1`, interface
`apps/desktop/src/index/GearBudget.tsx` (la même carte pour les deux jeux).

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

## Achats comparés au craft (lot 2)

Case « Comparer avec les objets en vente », cochée par défaut. Pour chaque objet porté, une fois ses
crafts calculés, Augur interroge le site de trade, sur l'appui du joueur et aux limites renvoyées
par GGG (`X-Rate-Limit-*`, `augur-ratelimit`) : une recherche, puis un `fetch` des
10 annonces les moins chères (`trade_price::objets_en_vente`, `objets_en_vente_poe1`).

- La recherche est celle de « Ou acheter » : stats pondérées de l'emplacement (Alt+U en PoE 2,
  poids de Path of Building en PoE 1), prix maximal = le budget global, triée par prix croissant,
  vendeurs choisis dans Réglages (Instant Buyout, en personne).
- Chaque annonce est lue (`cote::objets_annonces` : mods sans balises, propriétés, qualité, prix,
  vendeur, whisper), son prix converti au cours du marché (Exalted en PoE 2, Chaos en PoE 1 depuis
  les prix de la Forge, `poe1::forge::repartition::taux_trade`), puis son gain calculé à la place
  de l'objet porté : moteur d'Augur avec les défenses de l'annonce en PoE 2
  (`comparaison::amelioration_objet`, `repartition::gain_annonce`), Path of Building embarqué en
  PoE 1 (objet réécrit au format PoB, `ObjetAnnonce::texte_pob`).
- Les annonces qui rapportent au moins 0,1 % deviennent des options de la pièce, à côté de ses
  crafts : le sac à dos choisit au plus une option par pièce, craft **ou** achat.
- Une pièce montre l'achat retenu (objet, prix demandé et converti, gain, vendeur, mods), ou le
  meilleur achat trouvé (gain par unité de prix) s'il n'est pas retenu ; « Copier le message au
  vendeur » met le whisper du site dans le presse-papiers.
- Au premier refus (429, réseau), plus aucune requête : les pièces suivantes n'ont que des crafts
  et la carte le dit. Sans cours des devises (PoE 2), pas d'achat comparé.

## Avancement et arrêt

Avancement et arrêt partagés avec le plan du build (`get_build_craft_progress`,
`cancel_build_craft`).

## Limites connues

- Une à quelques minutes : une quinzaine de plans de Forge par objet porté (environ 15-20 s par
  objet sur 4 cœurs en release).
- Gain total approximatif : la somme des gains de chaque pièce, recalculés chacun seul par le moteur.
- Achats : 10 annonces par pièce (les moins chères qui passent le minimum pondéré), pas tout le
  marché ; gain d'une annonce approximatif en PoE 2 si l'objet a des mods que le moteur ne traduit
  pas. Deux requêtes par objet porté : avec beaucoup d'objets, la limite de GGG peut arrêter la
  recherche en route (la carte le signale). Requêtes non testables depuis le cloud (403 du site) :
  vérifiées sur des réponses enregistrées.
- PoE 1 : un essai PoB par craft candidat et par annonce (une à quelques minutes).
- Les emplacements vides et les uniques ne sont pas repris (sans cible, rien ne dit quoi y mettre) ;
  avec un personnage cible, voir le [plan de craft du build](craft-genere.md).

## Lots

- Lot 1 (#284) : PoE 2 sans cible.
- Lot 2 : achats chiffrés par le site de trade, mis en balance avec le craft (ci-dessus).
- Lot 3 : PoE 1 (gain par Path of Building PoE 1, coûts en Chaos ; `proposition::proposer_sans_cible`
  PoE 1, portage du sans-cible PoE 2).
- Lot 4 : la même répartition optimale dans le [plan de craft du build](craft-genere.md) (avec
  cible), PoE 2 et PoE 1 : emplacements vides financés d'abord, le reste par le sac à dos.
