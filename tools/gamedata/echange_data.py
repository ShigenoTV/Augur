#!/usr/bin/env python3
"""Génère `crates/poe2-core/data/echange.json` : correspondance des objets de l'échange de devises
officiel de PoE 2 (identifiants `Metadata/Items/...`) avec leur nom anglais et leur page/identifiant
de cote dans Augur.

L'échange de devises de GGG (https://web.poecdn.com/api/currency-exchange/poe2/<heure>) ne nomme les
objets que par leur chemin interne. Augur cote les objets par leur nom (overlay) et la Forge par des
identifiants courts (`exalted`, `divine`, `aug`, `omen-of-light`…, les mêmes que ceux du site de
trade pour les devises). Ce script relie les trois :

- nom : RePoE PoE 2 `base_items.json` (clé = chemin interne) ;
- catégorie et identifiant : pages d'échange de poe.ninja déjà téléchargées (`--ninja DOSSIER`,
  un fichier `<Catégorie>.json` par page), sinon le fichier existant, sinon le nom en minuscules
  avec des tirets (« Omen of Light » -> `omen-of-light`).

Utilisation :

    python tools/gamedata/echange_data.py --base-items base_items.json \
        [--ninja DOSSIER] [--out crates/poe2-core/data/echange.json]

Python 3.11+, bibliothèque standard seulement.
"""

from __future__ import annotations

import argparse
import json
import re
from pathlib import Path

RACINE = Path(__file__).resolve().parents[2]
SORTIE = RACINE / "crates" / "poe2-core" / "data" / "echange.json"

# Classes d'objets que l'échange de devises propose (relevé du 04/12/2026), plus leurs voisines.
CLASSES = {
    "StackableCurrency",
    "SoulCore",
    "Support Skill Gem",
    "Omen",
    "UncutSkillGemStackable",
    "UncutReservationGemStackable",
    "UncutSupportGemStackable",
    "MapFragment",
    "VaultKey",
    "PinnacleKeyStackable",
    "AtlasCurrency",
    "Expedition2Logbooks",
    "Breachstone",
    "IncubatorStackable",
    "DelveStackableSocketableCurrency",
}


def slug(nom: str) -> str:
    """Identifiant à la façon de poe.ninja : minuscules, apostrophes retirées, tirets."""
    s = nom.lower().replace("'", "").replace("’", "")
    return re.sub(r"[^a-z0-9]+", "-", s).strip("-")


def categorie_probable(nom: str, classe: str) -> str:
    """Page poe.ninja probable d'un objet qu'aucune page n'a encore listé (même logique que
    `poe2_core::cote`)."""
    n = nom.lower()
    if classe == "Omen" or n.startswith("omen of"):
        return "Ritual"
    if "essence" in n:
        return "Essences"
    if "soul core" in n:
        return "SoulCores"
    if classe.startswith("Uncut"):
        return "UncutGems"
    if classe == "Support Skill Gem":
        return "LineageSupportGems"
    if "alloy" in n:
        return "Verisium"
    if "idol" in n:
        return "Idols"
    if "rune" in n:
        return "Runes"
    if "catalyst" in n or "breach" in n:
        return "Breach"
    return ""


def lire_ninja(dossier: Path | None) -> dict[str, tuple[str, str]]:
    """Nom (minuscules) -> (catégorie, identifiant) d'après les pages poe.ninja."""
    out: dict[str, tuple[str, str]] = {}
    if dossier is None:
        return out
    for f in sorted(dossier.glob("*.json")):
        doc = json.loads(f.read_text(encoding="utf-8"))
        for it in doc.get("items", []):
            nom, ident = it.get("name"), it.get("id")
            if nom and ident:
                out.setdefault(nom.lower(), (f.stem, ident))
    return out


def generer(base_items: dict, ninja: dict[str, tuple[str, str]], ancien: dict) -> dict:
    out = {}
    for meta, b in sorted(base_items.items()):
        if b.get("item_class") not in CLASSES:
            continue
        nom = (b.get("name") or "").strip()
        if (
            not nom
            or "[DNT]" in nom
            or nom.startswith("[UNUSED]")
            or nom.lower() == "coming soon"
        ):
            continue
        # Seules les gemmes de lignée (« Ailith's Chimes »…) passent par l'échange.
        if (
            b.get("item_class") == "Support Skill Gem"
            and nom.lower() not in ninja
            and "'s " not in nom
            and not meta.startswith("Metadata/Items/Gem/")
        ):
            continue
        if nom.lower() in ninja:
            cat, ident = ninja[nom.lower()]
        elif meta in ancien and ancien[meta][0] == nom:
            cat, ident = ancien[meta][1], ancien[meta][2]
        else:
            cat, ident = categorie_probable(nom, b.get("item_class", "")), slug(nom)
        out[meta] = [nom, cat, ident]
    return out


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--base-items", type=Path, required=True)
    ap.add_argument("--ninja", type=Path)
    ap.add_argument("--out", type=Path, default=SORTIE)
    a = ap.parse_args(argv)
    base = json.loads(a.base_items.read_text(encoding="utf-8"))
    ancien = json.loads(a.out.read_text(encoding="utf-8")) if a.out.exists() else {}
    table = generer(base, lire_ninja(a.ninja), ancien)
    texte = (
        "{\n"
        + ",\n".join(
            f"  {json.dumps(k)}: {json.dumps(v, ensure_ascii=False)}"
            for k, v in table.items()
        )
        + "\n}\n"
    )
    a.out.write_text(texte, encoding="utf-8")
    print(f"{len(table)} objets de l'échange de devises")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
