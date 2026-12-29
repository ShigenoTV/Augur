# Monnaie des budgets

Chaque champ budget d'Augur a, juste à côté, une liste « exalts / chaos / divines » (PoE 2) ou
« chaos / divines » (PoE 1). Le joueur saisit son budget dans la monnaie qui lui parle ; Augur le
ramène dans la monnaie des calculs (Exalted en PoE 2, Chaos en PoE 1) au cours du marché, celui de
la table de prix de la Forge (correction du joueur, sinon cote du marché, sinon valeur indicative),
le même que pour l'affichage des coûts. Sous le champ, « Soit … au cours du marché » donne le
montant converti.

## Où

- Copilot : craft proposé selon budget (avec et sans cible, PoE 2 et PoE 1), craft généré depuis la
  cible, plan de craft du build, répartir un budget sur l'équipement.
- Overlay : « Crafts proposés selon budget » sous « vers la cible » (boutons ex / c / div, maniables
  à la souris).
- Forge : « Avec mon budget » (PoE 2 et PoE 1).
- Réglages : budget de la recherche d'upgrades (Alt+U). En PoE 2, la devise choisie est passée telle
  quelle au site de trade (filtre de prix `exalted`, `chaos` ou `divine`), sans conversion ; elle
  vaut aussi pour « Ou acheter » et la recherche de l'objet cible.

## Choix gardé

Un seul choix par jeu, gardé dans le stockage local (clés `augur.deviseBudgetPoe2` et
`augur.deviseBudgetPoe1`), commun à la fenêtre principale et à l'overlay : changer la monnaie dans un
champ la change dans tous les autres. Tant que le joueur n'a rien choisi : Exalted en PoE 2, monnaie d'affichage des coûts en PoE 1, comme avant.
Le budget Alt+U garde sa propre devise dans les réglages (`upgradeBudgetCurrency`).

Une monnaie sans cours connu (prix pas encore relevés) est grisée ; un choix enregistré sans cours
retombe sur la monnaie des calculs.

Code : `apps/desktop/src/index/deviseBudget.ts` (conversion, choix gardé),
`DeviseBudgetSelect.tsx` (liste, boutons de l'overlay, ligne de conversion).
