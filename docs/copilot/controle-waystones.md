# Contrôle des Waystones (PoE 2) et des cartes (PoE 1)

Ctrl+C sur une Waystone (PoE 2) ou une carte (PoE 1) : au-dessus de l'overlay, chaque mod est
surligné selon la marque choisie par le joueur, comme le « map check » d'Exiled Exchange 2.
Idée retenue par Max le 18/12/2026 (Waystones), étendue aux cartes de PoE 1 le 28/12/2026.

- Un clic sur un mod fait tourner sa marque : à éviter (rouge), gênant (orange), voulu (vert),
  puis sans marque. La marque vaut pour toutes les Waystones (ou cartes) suivantes du profil actif.
- Trois profils (boutons 1, 2, 3), par exemple farm, boss ou rapide.
- En tête : nombre de mods à éviter (ou gênants) et de mods voulus.
- Clé d'un mod : son texte, chiffres remplacés par « # », en minuscules (« Monsters deal 25% … »
  et « … 30% … » ont la même marque).
- Réglages `waystones` (PoE 2) et `maps` (PoE 1) de `settings.json`, gardés à part (500 mods
  marqués au plus par profil), commande `set_waystone_check` (argument `game`).
  Code : `apps/desktop/src/overlay/waystone.ts`, `WaystonePanel.tsx`.
- PoE 1 : toute carte de classe « Maps » (cartes rouges, T17, Blighted, Blight-ravaged). Le panneau
  s'affiche au-dessus de la cote poe.ninja de la carte. Une carte non identifiée n'a pas de mods.
- Le parseur range More Maps, More Divination Cards et Monster Level dans les propriétés, et écarte
  le mode d'emploi (« Travel to this Map… », « Can be used in a Map Device… ») des mods.
- La Waystone est traitée comme un objet « prix seul » (pas de comparaison au personnage) ;
  sa cote trade reste sur Ctrl+D.
