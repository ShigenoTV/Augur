#!/usr/bin/env python3
"""Génère `crates/poe2-core/data/augments.json` : runes, Soul Cores, Idols et autres objets à
sertir de PoE 2, avec les lignes qu'ils ajoutent selon la classe d'objet. Sert à l'éditeur de la
cote (Ctrl+D) : le joueur ajoute une rune à l'objet avant de le coter.

Sources RePoE PoE 2 (https://repoe-fork.github.io/poe2/) : `augments.json` (effets par catégorie)
et `base_items.min.json` (nom anglais). Seul l'effet principal (`stat_text`) est gardé : l'effet
« bonded » ne s'applique que sous condition.

Utilisation :

    python tools/gamedata/augments_data.py --augments augments.json \
        --base-items base_items.min.json [--out crates/poe2-core/data/augments.json]

Python 3.11+, bibliothèque standard seulement.
"""

from __future__ import annotations

import argparse
import json
import re
from pathlib import Path

RACINE = Path(__file__).resolve().parents[2]
SORTIE = RACINE / "crates" / "poe2-core" / "data" / "augments.json"

ARMURES = ["Body Armours", "Boots", "Helmets", "Gloves", "Shields", "Bucklers", "Foci"]
MARTIALES = [
    "Bows", "Crossbows", "Quarterstaves", "One Hand Maces", "Two Hand Maces", "Spears",
    "Daggers", "Claws", "One Hand Swords", "Two Hand Swords", "One Hand Axes", "Two Hand Axes",
    "Flails", "Talismans",
]  # fmt: skip
LANCEURS = ["Wands", "Staves", "Sceptres"]

# Catégorie RePoE -> classes d'objets du jeu (texte « Item Class: … » du Ctrl+C).
CATEGORIES: dict[str, list[str]] = {
    "All": ARMURES + MARTIALES + LANCEURS,
    "Armour": ARMURES,
    "Body Armour": ["Body Armours"],
    "Boots": ["Boots"],
    "Helmet": ["Helmets"],
    "Gloves": ["Gloves"],
    "Shield": ["Shields"],
    "Buckler": ["Bucklers"],
    "Buckler or Targe": ["Bucklers", "Shields"],
    "Non-parrying Shields": ["Shields"],
    "Focus": ["Foci"],
    "Martial Weapon": MARTIALES,
    "Martial Or Caster Weapon": MARTIALES + LANCEURS,
    "Martial Weapon Wand or Staff": MARTIALES + ["Wands", "Staves"],
    "Caster Weapon": LANCEURS,
    "Wand or Staff": ["Wands", "Staves"],
    "Wand": ["Wands"],
    "Staff": ["Staves"],
    "Sceptre": ["Sceptres"],
    "Bow": ["Bows"],
    "Crossbow": ["Crossbows"],
    "Crossbow Bow or Spear": ["Crossbows", "Bows", "Spears"],
    "Quarterstaff": ["Quarterstaves"],
    "Quarterstaff or Spear": ["Quarterstaves", "Spears"],
    "Spear": ["Spears"],
    "Dagger": ["Daggers"],
    "Sword": ["One Hand Swords", "Two Hand Swords"],
    "One Hand Sword": ["One Hand Swords"],
    "Two Hand Sword": ["Two Hand Swords"],
    "One Hand Mace": ["One Hand Maces"],
    "Two Hand Mace": ["Two Hand Maces"],
    "One Hand Mace or Quarterstaff": ["One Hand Maces", "Quarterstaves"],
    "Maces or Talisman": ["One Hand Maces", "Two Hand Maces", "Talismans"],
    "Talisman": ["Talismans"],
    "Trap": ["Traps"],
}

LIEN = re.compile(r"\[([^\]|]*)(?:\|([^\]]*))?\]")


def texte(ligne: str) -> str:
    """« +14% to [Resistances|Fire Resistance] » -> « +14% to Fire Resistance »."""
    return LIEN.sub(lambda m: m.group(2) or m.group(1), ligne).strip()


def genre(type_name: str) -> str:
    return texte(type_name) or "Augment"


def construire(augments: dict, bases: dict) -> tuple[list[dict], list[str]]:
    """Liste triée par nom ; renvoie aussi les catégories inconnues (à ajouter ci-dessus)."""
    sortie, inconnues = [], set()
    for chemin, a in augments.items():
        nom = (bases.get(chemin) or {}).get("name")
        if not nom:
            continue
        effets = []
        for cat, effet in sorted(a.get("categories", {}).items()):
            classes = CATEGORIES.get(cat)
            if classes is None:
                inconnues.add(cat)
                continue
            lignes = [l for t in effet.get("stat_text", []) for l in texte(t).split("\n") if l.strip()]
            if lignes:
                effets.append({"categorie": cat, "classes": classes, "lignes": lignes})
        if effets:
            sortie.append(
                {
                    "nom": nom,
                    "genre": genre(a.get("type_name", "")),
                    "niveau": a.get("required_level") or 0,
                    "effets": effets,
                }
            )
    sortie.sort(key=lambda a: (a["genre"], a["niveau"], a["nom"]))
    return sortie, sorted(inconnues)


def main(argv: list[str] | None = None) -> int:
    p = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    p.add_argument("--augments", required=True, type=Path)
    p.add_argument("--base-items", required=True, type=Path)
    p.add_argument("--out", type=Path, default=SORTIE)
    a = p.parse_args(argv)
    augments = json.loads(a.augments.read_text(encoding="utf-8"))
    bases = json.loads(a.base_items.read_text(encoding="utf-8"))
    liste, inconnues = construire(augments, bases)
    if inconnues:
        print("catégories inconnues : " + ", ".join(inconnues))
        return 1
    a.out.write_text(json.dumps(liste, ensure_ascii=False, separators=(",", ":")) + "\n", encoding="utf-8")
    print(f"{len(liste)} objets à sertir -> {a.out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
