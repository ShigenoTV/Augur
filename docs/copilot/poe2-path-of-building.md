# PoE 2 : comparaison d'objets par Path of Building PoE 2

En mode PoE 2, l'overlay fait tourner **Path of Building PoE 2** lui-même, sans fenêtre,
dans le LuaJIT embarqué (crate `crates/pob-poe2`, bibliothèque `mlua`), comme le fait déjà
le mode PoE 1 (`poe1-path-of-building.md`). Le moteur d'Augur (`poe2-core`) prend le relais :

- tant que PoB démarre (quelques secondes, en tâche de fond, au lancement de l'appli, à
  l'import du code PoB ou au passage en PoE 2) ;
- quand PoB ne reconnaît pas l'objet copié, ou n'a pas d'emplacement pour lui ;
- pour les joyaux, flacons et charmes, que PoB ne compare pas ici.

PoB calcule tout le build : compétence principale avec ses mécaniques propres (cadences de
touche, exposition, minions…), passifs, mods et supports. Son résultat n'a donc pas de
lignes « supposé » ni de badge ; le résultat du moteur d'Augur garde les siennes.

## Ce que fait l'overlay

1. Ctrl+C sur un objet : le texte copié va à PoB, qui le lit comme un objet collé.
2. PoB recalcule le build avec l'objet à la place de celui porté
   (`calcsTab:GetMiscCalculator()`), sur le jeu d'armes actif du build ; anneaux essayés aux
   deux emplacements, armes à une main dans les deux mains.
3. L'emplacement retenu est celui où l'objet rapporte le plus (DPS, puis EHP).

## Le paquet

`crates/pob-poe2/paquet/pob-poe2.tar.gz` (≈ 4,5 Mo) est préparé par
`tools/pob/paquet_pob_poe2.py` à partir d'un commit fixé de PoB PoE 2 (`VERSION`) : code
Lua, données du jeu sans les images, dernier arbre passif. Il est décompressé au premier
lancement dans le dossier de données locales d'Augur (`pob-poe2/<empreinte>/`).

PoB PoE 2 utilise des extensions récentes de LuaJIT (`+=`, `?.`, `continue`) : le LuaJIT
de `mlua` (luajit-src 210.7.4, septembre 2026) les a.

Mettre PoB à jour : `python tools/pob/paquet_pob_poe2.py --ref <tag ou commit>`, puis
`cargo test -p pob-poe2` et le banc de simulation (`tools/simulation`).
