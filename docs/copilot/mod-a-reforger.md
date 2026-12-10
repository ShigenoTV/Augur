# Quel mod reforger (PoE 2 et PoE 1)

Dans Copilot, carte « Quel mod reforger ? » : pour chaque objet rare porté par le personnage
importé (non corrompu, au moins deux mods explicites), Augur retire les mods un à un et
recalcule le DPS et l'EHP. Les mods sont classés du moins coûteux au plus coûteux à perdre ;
le premier est celui à reforger. Idée retenue par Max le 10/12/2026.

- PoE 2 : `crates/poe2-core/src/forge/reforge.rs` (moteur de comparaison d'Augur,
  `comparaison::amelioration`).
- PoE 1 : `augur_reforge` dans `crates/pob-poe1/src/augur_pob.lua` (Path of Building embarqué),
  classé dans `apps/desktop/src-tauri/src/poe1_calc.rs`.
- Commande `rank_reforge_mods`, interface `apps/desktop/src/index/ReforgeCard.tsx`.

## Calcul

1. Perte = perte de DPS en % + perte d'EHP en % (1 % de DPS vaut 1 % d'EHP, comme la
   recherche d'upgrades). Une résistance qui repasse sous le plafond fait chuter l'EHP.
2. Sans DPS calculé (compétence hors moteur en PoE 2), seul l'EHP compte et la carte le dit.
3. PoE 2 : les lignes sont regroupées en mods par le pool de la Forge (un mod hybride se retire
   d'un bloc), avec côté (préfixe, suffixe) et palier. Base inconnue de la Forge : une ligne =
   un mod, résultat marqué approximatif.
4. PoE 1 : une ligne = un mod (PoB ne dit pas quelles lignes forment un mod hybride) ; côté
   quand PoB le connaît, mods de l'établi signalés. Arme de rechange, flasques et jewels exclus.
5. Mods fracturés : listés à la fin, jamais proposés.

## Lien vers la Forge (PoE 2)

« Reforger dans la Forge » ouvre la Forge avec l'objet porté comme objet de départ et ses
autres mods à garder à leur palier actuel (six au plus, les plus coûteux à perdre d'abord).
Le joueur ajoute le mod qu'il veut à la place, puis calcule le plan.

## Limites connues

- Les mods implicites, enchantements et runes ne sont pas classés.
- Les données de jeu restent celles d'avant la 1.0 tant que RePoE 1.0 n'est pas intégré.
