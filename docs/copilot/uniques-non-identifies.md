# Uniques non identifiés (PoE 2)

Ctrl+C ou Ctrl+D sur un unique non identifié : au-dessus de l'overlay, la liste des uniques qui
peuvent avoir cette base. Un clic cote l'unique choisi (une recherche sur le site de trade), comme
s'il était identifié, à la manière d'Exiled Exchange 2. Idée retenue par Max le 18/12/2026.

- Table `crates/poe2-core/data/uniques-par-base.json` (type de base → uniques), générée par
  `tools/gamedata/uniques_data.py` depuis `items.ndjson` d'Exiled Exchange 2 (licence MIT) :
  RePoE ne donne pas la base d'un unique. La commande de mise à jour des données la régénère.
- Commandes `get_possible_uniques` et `identify_unique` (texte réécrit avec le nom, ligne
  « Unidentified » retirée, puis relu par le parseur) ; module `poe2_core::uniques`.
- Overlay : `apps/desktop/src/overlay/UniquesPossibles.tsx`. PoE 1 : non concerné.
