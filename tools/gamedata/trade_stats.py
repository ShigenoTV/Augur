#!/usr/bin/env python3
"""Identifiants de stats du site de trade pour les mods de Forge (`crates/poe2-core/data/trade-stats.json`).

« Crafter ou acheter » ouvre une recherche de l'objet visé sur le site de trade : chaque ligne d'un mod
voulu y devient un filtre de stat (`explicit.stat_…`). Ce script relie chaque texte de mod de
`forge.json.gz` (valeurs remplacées par `#`) à ses identifiants de trade, relevés dans les données
d'Exiled Exchange 2 (`renderer/public/data/en/stats.ndjson`, licence MIT, © Alexander Drozdov et
contributeurs). Les lignes utilisées par Forge, celles des mods de tablettes (`--mods`, `mods.min.json`
de RePoE, domaine `tablet`), et (`--toutes`, demande de Max du 21/12/2026 : « le check price price
tous les mods ») toutes les stats explicites du site de trade, pour que la cote Ctrl+D cherche
n'importe quel mod d'un objet (reliques, pierres de passage, joyaux, charmes, uniques, mods 1.0…).
Une stat « à option » (« # to Level of all Arc Skills », « Legacy of Gold ») garde son option
(`option`), un texte sans nombre qui vaut une valeur sa valeur (`valeur`), un texte fixe aucune
valeur (`fixe`).

Un texte peut avoir deux identifiants (stat globale et stat locale d'une pièce d'équipement : la
recherche accepte l'un ou l'autre). `negate` : le site de trade range la stat sous sa forme inverse
(« reduced » rangé en « increased » négatif).

La normalisation est la même que `poe2_core::forge::achat::normaliser` (un test Rust vérifie que chaque
ligne de mod de Forge est trouvée).

Utilisation :

    curl -sSLO https://raw.githubusercontent.com/Kvan7/Exiled-Exchange-2/master/renderer/public/data/en/stats.ndjson
    python tools/gamedata/trade_stats.py --forge crates/poe2-core/data/forge.json.gz \\
        --stats stats.ndjson --mods mods.min.json --toutes --out crates/poe2-core/data/trade-stats.json

Python 3.11+, bibliothèque standard seulement. Sortie déterministe.
"""

from __future__ import annotations

import argparse
import gzip
import json
import re
from pathlib import Path

SCHEMA = 1
SOURCE = (
    "Exiled Exchange 2, renderer/public/data/en/stats.ndjson "
    "(https://github.com/Kvan7/Exiled-Exchange-2), licence MIT"
)

_PLAGE = re.compile(r"\(-?\d+(?:\.\d+)?--?\d+(?:\.\d+)?\)")
_NOMBRE = re.compile(r"(?<![\w#])[+-]?\d+(?:\.\d+)?")


def normaliser(ligne: str) -> str:
    """Texte d'une ligne de mod, valeurs remplacées par `#`, signe « + » retiré, en minuscules."""
    t = _PLAGE.sub("#", ligne)
    t = _NOMBRE.sub("#", t)
    t = t.replace("+#", "#")
    # Mod sur plusieurs lignes : les espaces autour des retours à la ligne ne comptent pas.
    return "\n".join(l.strip() for l in t.split("\n")).strip().lower()


def lignes_forge(chemin: Path) -> set[str]:
    with gzip.open(chemin, "rt", encoding="utf-8") as f:
        donnees = json.load(f)
    lignes: set[str] = set()
    for mod in donnees["mods"]["mods"]:
        for ligne in mod["texte"].split("\n"):
            n = normaliser(ligne)
            if n:
                lignes.add(n)
    return lignes


def lignes_tablettes(mods: dict) -> set[str]:
    """Lignes des préfixes et suffixes de tablettes (domaine `tablet` de RePoE), normalisées."""
    from import_repoe import clean_text

    lignes: set[str] = set()
    for mod in mods.values():
        if mod.get("domain") != "tablet" or mod.get("generation_type") not in ("prefix", "suffix"):
            continue
        for ligne in clean_text(mod.get("text") or "").split("\n"):
            n = normaliser(ligne)
            if n:
                lignes.add(n)
    return lignes


# Genres de lignes du site de trade gardés en plus des explicites.
GENRES = ("implicit", "enchant", "rune", "skill")


def table_trade(lignes_ndjson) -> dict[str, dict]:
    """Texte normalisé -> {ids, negate} (première stat qui le reconnaît)."""
    table: dict[str, dict] = {}
    for brut in lignes_ndjson:
        brut = brut.strip()
        if not brut:
            continue
        stat = json.loads(brut)
        # Depuis décembre 2026, Exiled Exchange 2 regroupe les stats de même texte (stat locale d'une
        # pièce d'équipement et stat globale) sous `{"resolve": …, "stats": [...]}` : on réunit leurs
        # identifiants, comme quand ils étaient sur une seule ligne.
        groupe: dict[str, dict] = {}
        for sous in stat["stats"] if "resolve" in stat else [stat]:
            # Mods de reliques (Sanctum) : identifiants `sanctum.` quand la stat n'a pas d'explicite.
            ids_trade = (sous.get("trade") or {}).get("ids") or {}
            ids = ids_trade.get("explicit") or ids_trade.get("sanctum") or []
            # Autres genres de lignes (implicites, enchantements de corruption, runes, compétences
            # données par l'objet) : leurs propres identifiants, choisis selon le genre de la ligne.
            autres = {g: ids_trade[g] for g in GENRES if ids_trade.get(g)}
            if not ids and not autres:
                continue
            option = bool((sous.get("trade") or {}).get("option"))
            for m in sous.get("matchers", []):
                cle = normaliser(m["string"])
                entree = groupe.setdefault(cle, {"ids": []})
                if "value" in m and option:
                    # Stat « à option » (« # to Level of all Arc Skills », « Legacy of Gold ») : le
                    # site la cherche par son option, pas par une valeur.
                    entree["option"] = m["value"]
                elif "value" in m and "#" not in m["string"] and m["value"]:
                    # Texte sans nombre qui vaut une valeur (« Curse Enemies with Enfeeble on
                    # Block » = 100 % de chance) : la valeur cherchée est celle-ci.
                    entree["valeur"] = m["value"]
                elif "#" not in m["string"] and ("value" in m or re.search(r"\d", m["string"])):
                    # Texte fixe (« Chaos Resistance of Enemies in your Presence is 0 ») : le site
                    # n'a pas de valeur à comparer, la stat se cherche sans borne.
                    entree["fixe"] = True
                entree["ids"] = sorted(set(entree["ids"]) | set(ids))
                for g, i in autres.items():
                    entree[g] = sorted(set(entree.get(g, [])) | set(i))
                if m.get("negate"):
                    entree["negate"] = True
        for cle, entree in groupe.items():
            table.setdefault(cle, entree)
    return table


def lignes_toutes(table: dict[str, dict]) -> set[str]:
    """Toutes les stats explicites (et de reliques) du site de trade."""
    return set(table)


def construire(lignes: set[str], table: dict[str, dict]) -> dict:
    trouvees = {l: table[l] for l in sorted(lignes) if l in table}
    return {
        "schema": SCHEMA,
        "source": SOURCE,
        "stats": trouvees,
        "sans_stat": sorted(l for l in lignes if l not in table),
    }


def construire_toutes(lignes: set[str], table: dict[str, dict]) -> dict:
    """[`construire`] plus toutes les autres stats explicites du trade : les lignes de Forge sans
    stat restent signalées dans `sans_stat`."""
    sortie = construire(lignes, table)
    autres = construire(lignes_toutes(table), table)["stats"]
    sortie["stats"] = dict(sorted({**autres, **sortie["stats"]}.items()))
    return sortie


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    p.add_argument("--forge", type=Path, required=True)
    p.add_argument("--stats", type=Path, required=True)
    p.add_argument("--mods", type=Path, help="mods.min.json de RePoE (mods de tablettes)")
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--toutes", action="store_true", help="toutes les stats explicites du trade")
    a = p.parse_args()
    with a.stats.open(encoding="utf-8") as f:
        table = table_trade(f)
    lignes = lignes_forge(a.forge)
    if a.mods:
        lignes |= lignes_tablettes(json.loads(a.mods.read_text(encoding="utf-8")))
    sortie = construire_toutes(lignes, table) if a.toutes else construire(lignes, table)
    a.out.write_text(
        json.dumps(sortie, ensure_ascii=False, indent=1, sort_keys=True) + "\n", encoding="utf-8"
    )
    print(f"{len(sortie['stats'])} lignes reliées, {len(sortie['sans_stat'])} sans stat de trade")


if __name__ == "__main__":
    main()
