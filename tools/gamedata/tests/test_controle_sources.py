"""Tests du contrôle des données de Forge contre Craft of Exile et poe2db (pytest, sans réseau)."""

from __future__ import annotations

import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent), str(HERE.parents[1] / "theorycraft")]

import controle_sources as cs

LANGUE = [
    "Rings",  # 0
    "Tower Shields",  # 1
    "Orb of Transmutation",  # 2
    "Blazing Flux",  # 3
    "Omen of the Blessed",  # 4
    "Essence of the Body",  # 5
    "Essence of Haste",  # 6
    "Abyss Tablet",  # 7
]


def _coe() -> dict:
    return {
        "classes": {
            "entries": [
                {"id": 1, "label": 0, "class": 5},
                {"id": 2, "label": 1, "class": 26},
                {"id": 3, "label": 7, "class": 107},
            ]
        },
        "modgroups": {
            "entries": [
                {"id": 10, "domain": 1, "type": 1, "influence": 6},
                {"id": 11, "domain": 1, "type": 2, "influence": 1011},
            ]
        },
        "mods": {
            "entries": [
                {"id": 1, "key": "Life1", "group": 10},
                {"id": 2, "key": "Life2", "group": 10},
                {"id": 3, "key": "Armour1", "group": 10},
                {"id": 4, "key": "ConquerorsRingFoo1", "group": 11},
            ]
        },
        "classmods": {
            "1": {"1": 1000, "2": 500, "4": 100},
            "2": {"3": 800},
            "3": {"1": 1},
        },
        "items": {
            "entries": [{"label": 2}, {"label": 3}, {"label": 4}],
            "index": {"100": 0, "101": 1, "102": 2},
        },
        "methods": {
            "crafting": [
                {
                    "label": "Currencies",
                    "elements": [{"handler": "poe2_transmutation", "item": 100}],
                },
                {"label": "Fluxes", "elements": [{"handler": "poe2_fire_flux", "item": 101}]},
            ],
            "omens": {"entries": [{"item": 102, "action": "OmenOnDivineRerollImplicits"}]},
        },
        "essences": {
            "entries": [{"id": 0, "label": 5, "type": 3}, {"id": 1, "label": 6, "type": 3}],
            "byessences": {"0": {"5": [1], "26": [3]}, "1": {"5": [2]}},
        },
    }


def _forge(classe_bouclier: str = "TowerShield", cible_bouclier: str = "TowerShield") -> dict:
    spawn = [{"tag": "default", "weight": 1}]
    return {
        "repoe_version": "1.0.0.4.3",
        "bases": {
            "bases": [
                {"id": "R", "nom": "Gold Ring", "classe": "Ring", "tags": []},
                {"id": "S", "nom": "Golden Shield", "classe": classe_bouclier, "tags": ["str_armour"]},
            ]
        },
        "mods": {
            "mods": [
                {"id": "Life1", "domaine": "item", "spawn": spawn},
                {"id": "Life2", "domaine": "item", "spawn": spawn},
                {"id": "Armour1", "domaine": "item", "spawn": spawn},
                {"id": "Old1", "domaine": "item", "spawn": [{"tag": "default", "weight": 0}]},
                {"id": "New1", "domaine": "item", "spawn": spawn},
            ]
        },
        "releve": {
            "date_releve": "2026-11-05",
            "pages": {"Rings": {"poids": {"Life1": 1000, "Old1": 300}}},
            "complement": {"pages": {"Rings": {"poids": {"Life2": 250}}, "Shields_str": {"poids": {"Armour1": 800}}}},
        },
        "essences": [
            {"nom": "Essence of the Body", "cibles": {"Ring": ["Life1"], cible_bouclier: ["Armour1"]}},
        ],
    }


def test_poids_augur_fusionne_releve_complement_et_reportes():
    f = _forge()
    f["releve"]["reportes"] = {"mods": {"Life9": "Life1"}}
    p = cs.poids_augur(f)
    assert p["Rings"] == {"Life1": 1000, "Old1": 300, "Life2": 250, "Life9": 1000}
    assert p["Shields_str"] == {"Armour1": 800}


def test_poids_coe_par_page_et_boucliers_1_0():
    p = cs.poids_coe(_coe(), LANGUE)
    assert p["Rings"] == {"Life1": 1000, "Life2": 500, "ConquerorsRingFoo1": 100}
    assert p["Shields_str"] == {"Armour1": 800}
    assert p["Abyss_Tablet"] == {}  # poids 1 = non mesuré


def test_comparer_poids():
    r = cs.comparer_poids({"P": {"a": 1, "b": 2, "c": 3}}, {"P": {"a": 1, "b": 5, "d": 4}})
    assert r["identiques"] == 1
    assert r["differents"] == [("P", "b", 2, 5)]
    assert r["a_seul"] == [("P", "c", 3)]
    assert r["b_seul"] == [("P", "d", 4)]


def test_mods_et_familles_a_part():
    communs, familles = cs.mods_coe(_coe())
    assert communs == {"Life1", "Life2", "Armour1"}
    assert familles == {1011: ["ConquerorsRingFoo1"]}
    assert cs.nom_famille(["ConquerorsRingFoo1", "ConquerorsBeltBar1"]) == "Conquerors…"
    assert cs.mods_augur(_forge()) == {"Life1", "Life2", "Armour1", "New1"}


def test_composants_geres_vus_et_nouveaux():
    comp = cs.composants_coe(_coe(), LANGUE)
    assert comp == [
        ("Currencies", "Orb of Transmutation"),
        ("Fluxes", "Blazing Flux"),
        ("Omens", "Omen of the Blessed"),
    ]
    texte, attention = cs.rapport(
        _forge(), _coe(), LANGUE, "1.0.0.1", {"Orb of Transmutation"}, {"Omen of the Blessed": "implicites"}
    )
    assert "1 gérés par la Forge, 1 déjà examinés et non gérés, 1 nouveaux" in texte
    assert any("Blazing Flux" in a for a in attention)
    assert any("Conquerors" in a for a in attention)
    assert any("Essence(s) de Craft of Exile absente(s)" in a for a in attention)  # Essence of Haste


def test_essences_bouclier_detecte_une_classe_sans_base():
    # cible « Shield » alors que la 1.0 n'a plus que TowerShield / CrestShield / Targe
    ce = cs.controle_essences(_forge(cible_bouclier="Shield"), _coe(), LANGUE)
    assert ce["orphelines"] == [("Essence of the Body", "Shield")]
    assert ce["non_relies"] == []
    ok = cs.controle_essences(_forge(), _coe(), LANGUE)
    assert ok["orphelines"] == []


def test_pages_inutilisees():
    pc = {"Rings": {"a": 1}, "Gold_Ring": {"a": 1}, "Trarthan_Cannon": {"a": 1}, "Abyss_Tablet": {}}
    assert cs.pages_inutilisees(pc, _forge()) == ["Trarthan_Cannon"]
