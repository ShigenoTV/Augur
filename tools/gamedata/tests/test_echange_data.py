"""Tests de `echange_data.py` (objets de l'échange de devises officiel)."""

from __future__ import annotations

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import echange_data

BASES = {
    "Metadata/Items/Currency/CurrencyAddModToRare": {
        "name": "Exalted Orb",
        "item_class": "StackableCurrency",
    },
    "Metadata/Items/Currency/OmenOfLight": {
        "name": "Omen of Light",
        "item_class": "Omen",
    },
    "Metadata/Items/Currency/Nouvelle": {
        "name": "Hinekora's Lock",
        "item_class": "StackableCurrency",
    },
    "Metadata/Items/Gems/SupportGemFoo": {
        "name": "Foo",
        "item_class": "Support Skill Gem",
    },
    "Metadata/Items/Gems/SupportGemAilith": {
        "name": "Ailith's Chimes",
        "item_class": "Support Skill Gem",
    },
    "Metadata/Items/Armours/Boots/X": {"name": "Boots", "item_class": "Boots"},
    "Metadata/Items/Currency/Dnt": {
        "name": "[DNT] Truc",
        "item_class": "StackableCurrency",
    },
}


def test_generer() -> None:
    ninja = {"exalted orb": ("Currency", "exalted")}
    ancien = {
        "Metadata/Items/Currency/OmenOfLight": [
            "Omen of Light",
            "Ritual",
            "omen-de-test",
        ]
    }
    t = echange_data.generer(BASES, ninja, ancien)
    assert t["Metadata/Items/Currency/CurrencyAddModToRare"] == [
        "Exalted Orb",
        "Currency",
        "exalted",
    ]
    # Identifiant déjà connu : conservé.
    assert t["Metadata/Items/Currency/OmenOfLight"] == [
        "Omen of Light",
        "Ritual",
        "omen-de-test",
    ]
    # Nouvel objet : identifiant façon poe.ninja.
    assert t["Metadata/Items/Currency/Nouvelle"] == [
        "Hinekora's Lock",
        "",
        "hinekoras-lock",
    ]
    # Gemme de lignée gardée, support ordinaire, équipement et [DNT] écartés.
    assert "Metadata/Items/Gems/SupportGemAilith" in t
    assert "Metadata/Items/Gems/SupportGemFoo" not in t
    assert "Metadata/Items/Armours/Boots/X" not in t
    assert "Metadata/Items/Currency/Dnt" not in t


def test_main(tmp_path: Path) -> None:
    bases = tmp_path / "base_items.json"
    bases.write_text(json.dumps(BASES), encoding="utf-8")
    out = tmp_path / "echange.json"
    assert echange_data.main(["--base-items", str(bases), "--out", str(out)]) == 0
    t = json.loads(out.read_text(encoding="utf-8"))
    assert t["Metadata/Items/Currency/CurrencyAddModToRare"][2] == "exalted-orb"


def test_fichier_du_depot_couvre_les_devises() -> None:
    t = json.loads((echange_data.SORTIE).read_text(encoding="utf-8"))
    assert t["Metadata/Items/Currency/CurrencyModValues"] == [
        "Divine Orb",
        "Currency",
        "divine",
    ]
    assert t["Metadata/Items/Currency/CurrencyRerollRare"] == [
        "Chaos Orb",
        "Currency",
        "chaos",
    ]
