#!/usr/bin/env bash
# Plan B du patch 1.0 : produire nous-mêmes l'export RePoE PoE 2 quand repoe-fork tarde à publier.
#
# RePoE (https://github.com/repoe-fork/repoe, licence MIT) lit les fichiers du jeu avec PyPoE
# directement sur le serveur de patch de GGG (adresse donnée par https://ggpk.exposed) : il ne faut ni
# le jeu installé, ni le PC de Max. Ce script :
#
#   1. clone repoe-fork/repoe et repoe-fork/PyPoE (ou les met à jour) dans un dossier de travail ;
#   2. exporte base_items, mods, stat_translations, skills et skill_gems pour PoE 2 ;
#   3. assemble un dossier prêt pour `mise_a_jour.py --depuis` (arbre PoB et stats de trade téléchargés
#      comme d'habitude), puis lance `mise_a_jour.py --essai --depuis` pour le rapport.
#
# Les stats de trade de RePoE (api/trade2/data/stats) ne servent pas à Augur et le site de trade refuse
# souvent les machines du cloud : le script les remplace par une liste vide (variable
# TRADE2_STATS_FILE, petite retouche locale de RePoE, rien n'est poussé chez eux).
#
# Essai du 22/11/2026 (jeu 0.5.5.10) : base_items.json, base_items.min.json, mods.min.json et
# skills.json identiques à l'octet près à l'export publié ; rapport de mise à jour : 0 différence.
# Durée : environ 4 minutes, dont le téléchargement des fichiers du jeu.
#
# Limite : PyPoE doit connaître le format des tables du jeu. Si la 1.0 change ce format, il faut
# attendre que repoe-fork/PyPoE mette à jour sa description des tables (souvent avant l'export
# RePoE lui-même). Régénérer cette description depuis poe-tool-dev/dat-schema brut ne suffit pas
# (essai du 22/11 : « No column BaseItemTypesKey found in ArmourTypes.dat64 »), le fork y ajoute
# ses propres corrections.
#
# Sortie de la 1.0 (11/12/2026, jeu 1.0.0.1) : la description des tables de repoe-fork/PyPoE datait
# de la 0.5. plan_b_retouches.py la régénère depuis poe-tool-dev/dat-schema (mis à jour le jour même)
# en gardant les anciens noms de colonnes en alias, et ajoute les petites retouches 1.0 de RePoE.
# Le texte des mods n'est plus calculé par RePoE (Augur le reconstruit) : export en 5 minutes environ.
# --version force la version du jeu sur le serveur de patch (ggpk.exposed peut retarder) ;
# --sans-schema garde la description des tables de la fork (quand elle sera à jour).
#
# Utilisation (depuis la racine du dépôt, Python 3.13) :
#
#     tools/gamedata/plan_b_repoe.sh [--travail DOSSIER] [--version 1.0.0.1] [--sans-schema]
#
# Ensuite, si le rapport est bon :
#
#     python tools/gamedata/mise_a_jour.py --depuis DOSSIER/sources --repoe-version <version>
#
set -euo pipefail

RACINE="$(cd "$(dirname "$0")/../.." && pwd)"
TRAVAIL="${TMPDIR:-/tmp}/augur-plan-b"
VERSION=""
SANS_SCHEMA=""
while [ $# -gt 0 ]; do
  case "$1" in
    --travail) TRAVAIL="$2"; shift ;;
    --version) VERSION="$2"; shift ;;
    --sans-schema) SANS_SCHEMA=1 ;;
    -h|--help) sed -n '2,44p' "$0"; exit 0 ;;
    *) echo "option inconnue : $1" >&2; exit 2 ;;
  esac
  shift
done
mkdir -p "$TRAVAIL"
TRAVAIL="$(cd "$TRAVAIL" && pwd)"
cd "$TRAVAIL"

etape() { printf '\n== %s\n' "$*"; }

etape "1. RePoE et PyPoE"
for depot in repoe PyPoE; do
  if [ -d "$depot/.git" ]; then
    git -C "$depot" fetch -q --depth 1 origin HEAD && git -C "$depot" reset -q --hard FETCH_HEAD && git -C "$depot" clean -fdq
  else
    git clone -q --depth 1 "https://github.com/repoe-fork/$depot" "$depot"
  fi
  echo "$depot : $(git -C "$depot" log -1 --format='%h du %ci')"
done
if [ ! -d venv ]; then python3 -m venv venv; fi
# shellcheck disable=SC1091
. venv/bin/activate
pip -q install -e ./PyPoE
pip -q install pydantic requests pillow
pip -q install -e ./repoe --no-deps

# Retouches locales de RePoE et PyPoE (stats de trade locales, adresse du serveur de patch, format 1.0
# des tables d'après dat-schema…) : voir plan_b_retouches.py.
python "$RACINE/tools/gamedata/plan_b_retouches.py" --travail "$TRAVAIL" ${SANS_SCHEMA:+--sans-schema}
echo '{"result":[]}' > trade2-vide.json

if [ -n "$VERSION" ] && [ -z "${AUGUR_CDN_URL:-}" ]; then
  export AUGUR_CDN_URL="https://patch-poe2.poecdn.com/$VERSION/"
fi
etape "2. Export RePoE PoE 2 (serveur de patch : ${AUGUR_CDN_URL:-$(curl -fsS 'https://ggpk.exposed/version?poe=2')})"
rm -rf export && mkdir export
# Un processus par module : tous ensemble, l'export 1.0 dépasse 8 Go de mémoire.
for module in base_items mods stat_translations skills skill_gems; do
  (cd repoe && TRADE2_STATS_FILE="$TRAVAIL/trade2-vide.json" \
    python -m RePoE.run_parser -2 -o "$TRAVAIL/export" "$module")
done

etape "3. Dossier de sources et rapport"
cd "$RACINE"
# Sources habituelles (arbre PoB, stats de trade d'Exiled Exchange 2…), puis remplacement des
# fichiers RePoE par notre export.
python tools/gamedata/mise_a_jour.py --essai --cache "$TRAVAIL/cache" --rapport "$TRAVAIL/rapport-publie.md" >/dev/null
rm -rf "$TRAVAIL/sources" && cp -r "$TRAVAIL/cache" "$TRAVAIL/sources"
for f in base_items.json base_items.min.json mods.min.json skills.json skill_gems.json; do
  cp "$TRAVAIL/export/$f" "$TRAVAIL/sources/$f"
done
cp "$TRAVAIL/export/stat_translations/stat_descriptions.min.json" "$TRAVAIL/sources/"
python tools/gamedata/mise_a_jour.py --essai --depuis "$TRAVAIL/sources" \
  ${VERSION:+--repoe-version "$VERSION"} --rapport "$TRAVAIL/rapport-plan-b.md"
echo
echo "Rapport : $TRAVAIL/rapport-plan-b.md"
echo "Pour appliquer : python tools/gamedata/mise_a_jour.py --depuis $TRAVAIL/sources --repoe-version <version>"
