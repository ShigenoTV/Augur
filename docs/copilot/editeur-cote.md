# Éditeur de la cote (PoE 2)

Sous les mods cherchés de la cote (Ctrl+D), « Éditer l'objet avant la cote » : le joueur ajoute des
runes (ou Soul Cores, Idols…) et change la qualité, puis la cote est relancée avec l'objet tel
qu'il serait, comme l'éditeur d'Exiled Exchange 2. Idée retenue par Max le 18/12/2026.

- Runes : liste des objets à sertir de la classe de l'objet, groupés par genre ; six au plus. Leurs
  lignes sont ajoutées comme mods de rune. Les résistances, attributs, vie, mana et vitesse comptent
  dans les totaux cherchés (pseudo du site de trade), comme les runes déjà serties.
- Qualité d'une armure ou d'une arme (0 à 20 %) : défenses et dégâts physiques affichés mis à
  l'échelle (100 + qualité) / (100 + qualité d'origine), à peu près.
- Catalyseur d'un bijou : seulement pour une copie Ctrl+Alt+C (les mods touchés portent
  « — N% Increased ») ; la qualité et ces marques changent ensemble, le parseur réapplique la hausse.
- Changer l'édition relance la cote une fois, avec la sélection automatique des mods.

Code : `crates/poe2-core/src/edition.rs`, `augments.rs` ; données
`crates/poe2-core/data/augments.json`, générées depuis RePoE (`augments.json`, `base_items.min.json`)
par `tools/gamedata/augments_data.py`, lancé par la commande de mise à jour des données. Overlay :
`apps/desktop/src/overlay/ItemEditor.tsx`. Commandes `get_item_editable` et `trade_price_check`
(paramètre `edition`).
