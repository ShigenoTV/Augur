# Contrôle des Waystones (PoE 2)

Ctrl+C sur une Waystone : au-dessus de l'overlay, chaque mod est surligné selon la marque choisie
par le joueur, comme le « map check » d'Exiled Exchange 2. Idée retenue par Max le 18/12/2026.

- Un clic sur un mod fait tourner sa marque : à éviter (rouge), gênant (orange), voulu (vert),
  puis sans marque. La marque vaut pour toutes les Waystones suivantes du profil actif.
- Trois profils (boutons 1, 2, 3), par exemple farm, boss ou rapide.
- En tête : nombre de mods à éviter (ou gênants) et de mods voulus.
- Clé d'un mod : son texte, chiffres remplacés par « # », en minuscules (« Monsters deal 25% … »
  et « … 30% … » ont la même marque).
- Réglage `waystones` de `settings.json` (500 mods marqués au plus par profil), commande
  `set_waystone_check`. Code : `apps/desktop/src/overlay/waystone.ts`, `WaystonePanel.tsx`.
- La Waystone est traitée comme un objet « prix seul » (pas de comparaison au personnage) ;
  sa cote trade reste sur Ctrl+D.
