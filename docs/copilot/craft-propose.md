# Craft proposé selon budget (lot 1 : PoE 2)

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

## Limites connues

- Calcul de quelques secondes : un plan par candidat (jusqu'à 21), en parallèle, avec 1 000 crafts
  simulés chacun au lieu de 4 000 dans la Forge.
- Les Rares ne sont pas cotés : la perte possible de l'objet s'affiche en alerte, pas en prix.
- Mods non reconnus de l'objet porté : comptés comme des mods sans intérêt.
- Mods fracturés : repérés par la balise `{fractured}` de l'export PoB.
- PoE 1 (lot 3), sans cible (lot 2) et depuis l'overlay (lot 4) : pas encore faits.
