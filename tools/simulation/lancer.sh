#!/usr/bin/env bash
# Banc de simulation : rejoue toutes les gemmes calculées par Augur dans PoB PoE 2
# et dans le moteur d'Augur, puis compare. Les arguments vont à analyse.py
# (--donnees FICHIER, --verifier FICHIER).
# Variables : OUTILS (défaut ~/.cache/augur-sim, voir preparer.sh), SIM (dossier
# de travail, défaut un dossier temporaire).
set -euo pipefail
ICI="$(cd "$(dirname "$0")" && pwd)"
RACINE="$(cd "$ICI/../.." && pwd)"
OUTILS="${OUTILS:-$HOME/.cache/augur-sim}"
export SIM="${SIM:-$(mktemp -d)}"
export POB2="$OUTILS/pob2" SIM_LIB="$OUTILS/lib" SIM_USER="$SIM/user"
mkdir -p "$SIM/builds" "$SIM_USER"
LUAJIT="$OUTILS/lib/luajit"
"$LUAJIT" "$ICI/inventaire.lua"
python3 "$ICI/plan.py" "$SIM" "$RACINE/crates/poe2-core/data/gemmes.json"
"$LUAJIT" "$ICI/banc.lua"
cargo build --release -q -p poe2-core --example simulation --manifest-path "$RACINE/Cargo.toml"
find "$SIM/builds" -name '*.xml' | sort | xargs "$RACINE/target/release/examples/simulation" \
  > "$SIM/augur.jsonl" 2>/dev/null
python3 "$ICI/analyse.py" "$SIM" "$@"
