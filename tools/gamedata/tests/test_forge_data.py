"""Tests du générateur des données embarquées par Forge (pytest, sans réseau)."""

from __future__ import annotations

import gzip
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))

import forge_data as fd


def _mod(
    id_: str, domaine: str = "item", essence: bool = False, poids: int = 1
) -> dict:
    return {
        "id": id_,
        "nom": id_,
        "domaine": domaine,
        "slot": "prefix",
        "groupe": "G",
        "groupes": ["G"],
        "type": "T",
        "niveau": 1,
        "texte": "",
        "spawn": [{"tag": "default", "weight": poids}],
        "stats": [{"id": "x", "min": 1, "max": 2}],
        "essence_seulement": essence,
    }


def test_filtre_et_champs():
    mods = {
        "schema": 1,
        "mods": [
            _mod("B"),
            _mod("A"),
            _mod("Desacralise", domaine="desecrated"),
            _mod("Essence", essence=True),
            _mod("Jamais", poids=0),
        ],
    }
    bases = {
        "schema": 1,
        "bases": [
            {
                "id": "b",
                "nom": "B",
                "classe": "Ring",
                "tags": [],
                "niveau_drop": 5,
                "implicites": [],
            }
        ],
    }
    d = fd.construire(mods, bases, {"pages": {}}, {"version_repoe": "0.5.5.7"})
    assert [m["id"] for m in d["mods"]["mods"]] == ["A", "B"]
    assert "stats" not in d["mods"]["mods"][0]
    assert d["bases"]["bases"] == [
        {"id": "b", "nom": "B", "classe": "Ring", "tags": [], "niveau_drop": 5}
    ]
    assert d["repoe_version"] == "0.5.5.7"


def test_sortie_deterministe(tmp_path: Path):
    d = {"schema": 1, "b": [2, 1], "a": "é"}
    a, b = tmp_path / "a.gz", tmp_path / "b.gz"
    fd.ecrire(d, a)
    fd.ecrire(d, b)
    assert a.read_bytes() == b.read_bytes()
    assert json.loads(gzip.decompress(a.read_bytes())) == d


def test_complement_dans_le_releve():
    mods = {"schema": 1, "mods": [_mod("A")]}
    bases = {"schema": 1, "bases": []}
    complement = {"source": "Craft of Exile", "pages": {"Daggers": {"poids": {"A": 500}}}}
    d = fd.construire(mods, bases, {"pages": {}}, {"version_repoe": "x"}, complement)
    assert d["releve"]["complement"]["pages"]["Daggers"]["poids"] == {"A": 500}
    sans = fd.construire(mods, bases, {"pages": {}}, {"version_repoe": "x"})
    assert "complement" not in sans["releve"]


def test_complement_remplace_les_poids_confirmes():
    mods = {"schema": 1, "mods": [_mod("A"), _mod("B")]}
    bases = {"schema": 1, "bases": []}
    releve = {"pages": {"Rings": {"poids": {"A": 500, "B": 100}}}}
    complement = {"pages": {}, "remplace_poe2db": {"Rings": {"A": 750}}}
    d = fd.construire(mods, bases, releve, {"version_repoe": "x"}, complement)
    assert d["releve"]["pages"]["Rings"]["poids"] == {"A": 750, "B": 100}
    assert "remplace_poe2db" not in d["releve"]["complement"]
    assert releve["pages"]["Rings"]["poids"]["A"] == 500  # entrée non modifiée


def test_essences_et_leurs_mods_garantis():
    mods = {"schema": 1, "mods": [_mod("A"), _mod("Reserve", poids=0), _mod("Autre", poids=0)]}
    bases = {"schema": 1, "bases": []}
    essences = {"essences": [{"id": "e", "nom": "E", "type": "perfect", "cibles": {"Ring": ["Reserve"], "Belt": ["A", "Reserve"]}}]}
    d = fd.construire(mods, bases, {"pages": {}}, {"version_repoe": "x"}, essences=essences)
    assert [m["id"] for m in d["mods"]["mods"]] == ["A", "Reserve"]
    assert d["essences"] == essences["essences"]
    assert "essences" not in fd.construire(mods, bases, {"pages": {}}, {"version_repoe": "x"})
    manquant = {"essences": [{"id": "e", "nom": "E", "type": "normal", "cibles": {"Ring": ["A", "Absent"]}}]}
    try:
        fd.construire(mods, bases, {"pages": {}}, {"version_repoe": "x"}, essences=manquant)
    except ValueError as err:
        assert "Absent" in str(err)
    else:
        raise AssertionError("mod garanti absent accepté")


def test_mods_de_desecration_des_liches():
    liche = {**_mod("AbyssModRingUlamanFoo", domaine="desecrated"), "tags": ["ulaman_mod", "unveiled_mod"]}
    sans_liche = {**_mod("AbyssModRingBar", domaine="desecrated"), "tags": ["unveiled_mod"]}
    carte = {**_mod("MapAbyss", domaine="desecrated"), "tags": ["kurgal_mod"]}
    normal = {**_mod("A"), "tags": ["life"]}
    mods = {"schema": 1, "mods": [liche, sans_liche, carte, normal]}
    d = fd.construire(mods, {"schema": 1, "bases": []}, {"pages": {}}, {"version_repoe": "x"})
    gardes = {m["id"]: m for m in d["mods"]["mods"]}
    assert sorted(gardes) == ["A", "AbyssModRingUlamanFoo"]
    assert gardes["AbyssModRingUlamanFoo"]["tags"] == ["ulaman_mod", "unveiled_mod"]
    assert "tags" not in gardes["A"]


def test_liche_des_mods_abyssaux_sans_etiquette():
    # RePoE 1.0.0.4 : mods abyssaux ajoutés à la 1.0 sans étiquette implicite de liche
    par_nom = {
        **_mod("AbyssModDaggerKurgalSuffixShadeLimit", domaine="desecrated"),
        "nom": "of Kurgal",
        "tags": [],
        "spawn": [{"tag": "dagger", "weight": 1}, {"tag": "default", "weight": 0}],
    }
    par_tirage = {
        **_mod("AbyssModTrapFoo", domaine="desecrated"),
        "nom": "Foo",
        "tags": [],
        "spawn": [{"tag": "trap", "weight": 1}, {"tag": "amanamu_mod", "weight": 1}],
    }
    implicite = {
        **_mod("AbyssModMaceBar", domaine="desecrated"),
        "nom": "Amanamu's",
        "tags": ["amanamu_mod"],
        "spawn": [{"tag": "mace", "weight": 1}, {"tag": "ulaman_mod", "weight": 1}],
    }
    mods = {"schema": 1, "mods": [par_nom, par_tirage, implicite]}
    d = fd.construire(mods, {"schema": 1, "bases": []}, {"pages": {}}, {"version_repoe": "x"})
    gardes = {m["id"]: m["tags"] for m in d["mods"]["mods"]}
    assert gardes == {
        "AbyssModDaggerKurgalSuffixShadeLimit": ["kurgal_mod"],
        "AbyssModTrapFoo": ["amanamu_mod"],
        "AbyssModMaceBar": ["amanamu_mod"],
    }


def test_mods_conquerors_gardes():
    """Les mods « Conquerors » (1.0) tirables sont gardés, ceux d'un autre domaine ou sans poids non."""
    mods = {
        "schema": 1,
        "mods": [
            _mod("ConquerorsAmuletFoo1", domaine="conquerors"),
            _mod("ConquerorsAmuletJamais1", domaine="conquerors", poids=0),
            _mod("ConquerorsVeteran1", domaine="monster"),
        ],
    }
    bases = {"schema": 1, "bases": []}
    d = fd.construire(mods, bases, {"pages": {}}, {"version_repoe": "1.0"})
    assert [m["id"] for m in d["mods"]["mods"]] == ["ConquerorsAmuletFoo1"]


def test_flux_cases_inconnues_videes():
    """Table des Fluxes : un mod absent des tables gardées devient une case vide."""
    mods = {"schema": 1, "mods": [_mod("FireResist1"), _mod("ColdResist1")]}
    bases = {"schema": 1, "bases": []}
    flux = {"lignes": [["FireResist1", "ColdResist1", "LightningResist1", None]]}
    d = fd.construire(mods, bases, {"pages": {}}, {"version_repoe": "1.0"}, flux=flux)
    assert d["flux"] == [["FireResist1", "ColdResist1", None, None]]
