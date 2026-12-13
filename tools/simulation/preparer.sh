#!/usr/bin/env bash
# Prépare les outils du banc : LuaJIT récent (PoB PoE 2 utilise ses extensions
# +=, ?. et continue), lua-utf8 compilé contre lui, et PoB PoE 2 à un commit fixé.
# Usage : preparer.sh [DOSSIER]   (défaut : ~/.cache/augur-sim)
set -euo pipefail
OUTILS="${1:-$HOME/.cache/augur-sim}"
LUAJIT_COMMIT=2460b3ff93a1c955de3d62cfc825de7d68dc272e
LUAUTF8_COMMIT=a845c5b7f89995b7e1f10e34608fd2fa37ea9d87
POB2_COMMIT="${POB2_COMMIT:-7567f615ecad84b2826537bbe2435cc93b764fa3}"
mkdir -p "$OUTILS/lib"
recuperer() { # dépôt commit dossier
  if [ ! -d "$3/.git" ]; then git init -q "$3"; git -C "$3" remote add origin "$1"; fi
  git -C "$3" fetch -q --depth 1 origin "$2"
  git -C "$3" checkout -q --force FETCH_HEAD
}
recuperer https://github.com/LuaJIT/LuaJIT.git "$LUAJIT_COMMIT" "$OUTILS/LuaJIT"
make -s -C "$OUTILS/LuaJIT" -j"$(nproc)" >/dev/null
cp "$OUTILS/LuaJIT/src/luajit" "$OUTILS/lib/luajit"
recuperer https://github.com/starwing/luautf8.git "$LUAUTF8_COMMIT" "$OUTILS/luautf8"
gcc -O2 -shared -fPIC -I"$OUTILS/LuaJIT/src" "$OUTILS/luautf8/lutf8lib.c" -o "$OUTILS/lib/lua-utf8.so"
recuperer https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2.git "$POB2_COMMIT" "$OUTILS/pob2"
echo "outils prêts dans $OUTILS"
