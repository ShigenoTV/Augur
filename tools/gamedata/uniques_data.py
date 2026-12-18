#!/usr/bin/env python3
"""Génère `crates/poe2-core/data/uniques-par-base.json` : pour chaque type de base de PoE 2, les
uniques qui peuvent l'avoir. Sert à l'overlay sur un unique non identifié : Augur propose les
uniques possibles, et le joueur cote celui qu'il choisit (comme Exiled Exchange 2).

Source : `items.ndjson` d'Exiled Exchange 2 (licence MIT,
https://github.com/Kvan7/Exiled-Exchange-2), une ligne par objet ; les uniques portent
`"namespace": "UNIQUE"` et `"unique": {"base": …}`. RePoE (`uniques.json`) ne donne pas la base.

Utilisation :

    python tools/gamedata/uniques_data.py --items items.ndjson \
        [--out crates/poe2-core/data/uniques-par-base.json]

Python 3.11+, bibliothèque standard seulement.
"""

from __future__ import annotations

import argparse
import json
from pathlib import Path

RACINE = Path(__file__).resolve().parents[2]
SORTIE = RACINE / "crates" / "poe2-core" / "data" / "uniques-par-base.json"


def construire(lignes: list[str]) -> dict[str, list[str]]:
    par_base: dict[str, set[str]] = {}
    for ligne in lignes:
        ligne = ligne.strip()
        if not ligne:
            continue
        o = json.loads(ligne)
        if o.get("namespace") != "UNIQUE":
            continue
        base = (o.get("unique") or {}).get("base")
        nom = o.get("refName") or o.get("name")
        if base and nom:
            par_base.setdefault(base, set()).add(nom)
    return {b: sorted(n) for b, n in sorted(par_base.items())}


def main(argv: list[str] | None = None) -> int:
    p = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    p.add_argument("--items", required=True, type=Path)
    p.add_argument("--out", type=Path, default=SORTIE)
    a = p.parse_args(argv)
    table = construire(a.items.read_text(encoding="utf-8").splitlines())
    a.out.write_text(json.dumps(table, ensure_ascii=False, indent=0) + "\n", encoding="utf-8")
    print(f"{sum(len(v) for v in table.values())} uniques sur {len(table)} bases -> {a.out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
