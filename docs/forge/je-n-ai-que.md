# Forge : mode « Je n'ai que… »

Le joueur indique les monnaies qu'il possède (case « Je n'ai que… » sous les mods voulus, PoE 2 et
PoE 1). La Forge ne se sert que de ces monnaies et cherche la méthode qui a la meilleure chance de
finir l'objet **sans rien racheter**. Le stock est gardé en local (`augur.forge.stock`,
`augur.forgePoe1.stock`).

## Calcul

1. Seules les monnaies, Omens, Essences, os, marques et Fluxes du stock sont permis (PoE 2 : les autres
   rejoignent `exclues` ; PoE 1 : elles perdent leur prix, donc leurs actions sont écartées).
2. Le plan au coût moyen minimal (prix du marché : il dépense le moins de valeur) est suivi sur des
   crafts simulés qui comptent chaque unité consommée (`verify_conso` en PoE 2, `bilan_stock` en
   PoE 1). Chance = part des crafts qui aboutissent sans dépasser le stock d'aucune monnaie.
3. Si une monnaie manque dans au moins 5 % des crafts, elle est mise de côté et un autre plan est
   calculé sans elle (4 plans au plus). Le plan à la meilleure chance est gardé, le moins cher à chance
   égale.

Bilan affiché : chance de finir, puis par monnaie ce que tu as, la consommation moyenne, la quantité
qui suffit 9 fois sur 10 et la part des crafts où elle manque ; « il te faudrait » pour finir 9 fois
sur 10 ; monnaies mises de côté ou non utilisées.

- PoE 2 : « Bases neuves en réserve » (vide : achetées au besoin) ; avec une valeur, les abandons
  sont comptés.
- PoE 1 : les bases neuves ne sont pas comptées. Chaque méthode de spam montre aussi sa chance avec
  les essais que le stock permet (la monnaie la plus juste limite), et les méthodes sont rangées de la
  plus sûre à la moins sûre. Une étape de fin (changement d'élément Harvest, Orb of Dominance,
  implicite Eldritch) est payée une fois : si le stock ne la couvre pas, la chance tombe à 0.

Code : `crates/poe2-core/src/forge/stock.rs`, `crates/poe2-core/src/poe1/forge/stock.rs`,
`apps/desktop/src/index/StockForge.tsx`.
