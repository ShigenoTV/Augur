# Comparer deux objets côte à côte

Dans l'overlay (PoE 2 et PoE 1), quand deux objets du même emplacement sont copiés
l'un après l'autre avec Ctrl+C, un encadré les met côte à côte sous l'objet copié :
DPS, EHP et les résistances qui diffèrent, avec l'écart (vert : l'objet copié fait mieux).

- Chaque objet est évalué contre l'objet porté, avec le même build : leurs valeurs
  « après » se comparent donc directement. Les deux anneaux comptent comme un seul
  emplacement.
- « Comparer les suivants à cet objet » fixe l'objet affiché comme référence : chaque
  objet copié ensuite lui est comparé, au lieu de l'objet copié juste avant.
  « retirer la référence » revient au fonctionnement normal.
- Pas de comparaison si l'emplacement, la compétence comparée ou le build de départ
  diffèrent (personnage réimporté entre les deux copies), ni pour un objet non supporté.
- Une résistance au-delà du plafond ne compte plus comme un gain.

Code : `apps/desktop/src/overlay/compare.ts` (logique, testée dans `compare.test.tsx`)
et `ComparePanel.tsx` (affichage). Rien n'est calculé en plus côté Rust : la comparaison
réutilise les deltas déjà calculés (Path of Building embarqué, moteur d'Augur en secours).
