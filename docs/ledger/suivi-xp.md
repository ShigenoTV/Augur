# Suivi d'XP (Ledger)

Carte « Suivi d'XP » de la page Ledger, et segment XP du bandeau Ledger. Idée reprise du suivi d'XP
d'Exiled Exchange 2.

## Ce qui est lu

Tout vient de `Client.txt` (lecture déjà faite par le Ledger, permise par GGG) :

- `… : <Nom> (<Classe>) is now level N` : niveau du personnage (les lignes de chat sont écartées) ;
- `Generating level N area "<id>"` : niveau de la zone. Villes et refuges sont ignorés, la dernière
  zone de jeu reste affichée.

Tant qu'aucun passage de niveau n'a été lu, le niveau du personnage se règle à la main dans la carte.

## Calcul

- Zone sûre : ⌊3 + niveau / 16⌋ niveaux d'écart sans pénalité. En PoE 2, pas de zone sûre quand le
  personnage dépasse la zone (formule d'EE2) ; en PoE 1, la zone sûre vaut dans les deux sens.
- Au-delà : ((niveau + 5) / (niveau + 5 + écart^2,5))^k, au moins 1 %, k = 1,3 (PoE 2) ou 1,5 (PoE 1).
- Les pénalités propres aux niveaux 95+ ne sont pas comptées.

Affichage : multiplicateur en %, couleur (vert 100 %, orange, rouge) et « marge » = niveaux de zone
encore possibles au-dessus sans pénalité.

Code : `crates/poe2-core/src/ledger/xp.rs`, `apps/desktop/src-tauri/src/client_log.rs` (événement
`augur://xp-changed`), `apps/desktop/src/index/XpCard.tsx`.
