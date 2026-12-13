# Banc de simulation PoB PoE 2

Compare le moteur DPS d'Augur (`poe2-core`) à Path of Building PoE 2 sur toutes les gemmes
calculées. Détails, résultats et écarts connus : `docs/moteur-calcul.md`, section « Banc de
simulation ».

- `preparer.sh [DOSSIER]` : LuaJIT, lua-utf8 et PoB PoE 2 (commits fixés).
- `lancer.sh [--donnees F] [--verifier F]` : inventaire (`inventaire.lua`), plan (`plan.py`),
  PoB (`banc.lua`), moteur (`cargo run --example simulation`), comparaison (`analyse.py`).
- Variables : `OUTILS` (défaut `~/.cache/augur-sim`), `SIM` (dossier de travail).
