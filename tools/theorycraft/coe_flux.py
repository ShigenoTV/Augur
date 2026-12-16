#!/usr/bin/env python3
"""Fluxes de PoE 2 (1.0) d'après Craft of Exile : mod de résistance équivalent de chaque élément.

Description des Fluxes dans les tables du jeu (RePoE `base_items`) : « Transforms a random Cold or
Lightning Resistance modifier on an item to an equivalent Fire Resistance modifier » (Blazing Flux ;
Chilling vers le froid, Crackling vers la foudre, Void Flux : feu, froid ou foudre vers le chaos). Les
tables du jeu ne disent pas quel mod est « équivalent ». Le fichier de données de l'émulateur de Craft of
Exile (`json/poe2/<version>/data.json`) le donne dans `mods.conversions` : lignes
`[feu, froid, foudre, chaos, résistance]` d'identifiants de mods ; le Flux (`flux` de l'émulateur) ne
lit que les lignes marquées résistance, comme le dit la description du jeu. On ne garde qu'elles,
sous les identifiants RePoE (`key`).

Règles de l'émulateur (`convertRandomModifier`), reprises par la Forge : le mod converti est tiré à
chances égales parmi les mods de l'objet qui ont une ligne, d'un élément de départ du Flux, et dont le
mod d'arrivée peut être posé (son groupe n'est pas déjà sur l'objet) ; un mod fracturé n'est pas changé.

    python3 tools/theorycraft/coe_flux.py --data data.json --date 2026-12-16 --version 1.0.0.1 \\
        --out tools/theorycraft/donnees/flux-coe.json

Python 3.11+, bibliothèque standard seulement.
"""

from __future__ import annotations

import argparse
import json
from pathlib import Path

from coe_poids import SOURCE, lire_js

ELEMENTS = ("fire", "cold", "lightning", "chaos")


def lignes(coe: dict) -> list[list[str]]:
    """Lignes de résistance `[feu, froid, foudre, chaos]` (identifiants RePoE), dans l'ordre de Craft
    of Exile. Une case vide (pas de mod de cet élément) reste `None`."""
    cle = {m["id"]: m["key"] for m in coe["mods"]["entries"]}
    out = []
    for ligne in coe["mods"]["conversions"]:
        if len(ligne) < 5 or ligne[4] is not True:
            continue
        out.append([cle.get(x) if x is not None else None for x in ligne[:4]])
    return out


def principal(argv: list[str] | None = None) -> int:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("--data", type=Path, required=True)
    p.add_argument("--date", required=True)
    p.add_argument("--version", required=True)
    p.add_argument("--out", type=Path, required=True)
    a = p.parse_args(argv)
    liste = lignes(lire_js(a.data))
    if not liste:
        raise SystemExit("aucune ligne de résistance dans mods.conversions : format changé ?")
    sortie = {
        "source": SOURCE,
        "date_releve": a.date,
        "version_donnees": a.version,
        "elements": list(ELEMENTS),
        "lignes": liste,
    }
    a.out.write_text(
        json.dumps(sortie, ensure_ascii=False, indent=1, sort_keys=True) + "\n", encoding="utf-8"
    )
    print(f"{a.out} : {len(liste)} lignes de résistances équivalentes")
    return 0


if __name__ == "__main__":
    raise SystemExit(principal())
