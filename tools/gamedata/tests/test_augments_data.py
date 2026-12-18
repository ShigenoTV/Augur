import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import augments_data

AUGMENTS = {
    "Metadata/Items/SoulCores/Desert": {
        "categories": {
            "Armour": {"stat_text": ["+14% to [Resistances|Fire Resistance]"], "bonded_stat_text": ["+20 to maximum Life"]},
            "Martial Weapon": {"stat_text": ["Adds 7 to 11 [Fire|Fire] Damage"]},
        },
        "required_level": 15,
        "type_name": "[Rune|Rune]",
    },
    "Metadata/Items/SoulCores/SansNom": {"categories": {"All": {"stat_text": ["x"]}}},
}
BASES = {"Metadata/Items/SoulCores/Desert": {"name": "Desert Rune"}}


def test_construit_les_effets_par_classe() -> None:
    liste, inconnues = augments_data.construire(AUGMENTS, BASES)
    assert inconnues == []
    assert len(liste) == 1
    rune = liste[0]
    assert (rune["nom"], rune["genre"], rune["niveau"]) == ("Desert Rune", "Rune", 15)
    armure = next(e for e in rune["effets"] if e["categorie"] == "Armour")
    assert armure["lignes"] == ["+14% to Fire Resistance"]
    assert "Body Armours" in armure["classes"] and "Foci" in armure["classes"]
    arme = next(e for e in rune["effets"] if e["categorie"] == "Martial Weapon")
    assert arme["lignes"] == ["Adds 7 to 11 Fire Damage"] and "Bows" in arme["classes"]


def test_signale_une_categorie_inconnue() -> None:
    _, inconnues = augments_data.construire(
        {"a": {"categories": {"Nouvelle": {"stat_text": ["x"]}}}}, {"a": {"name": "A"}}
    )
    assert inconnues == ["Nouvelle"]
