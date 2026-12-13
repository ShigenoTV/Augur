"""Tests de `arbre_lua.py` (arbre passif de PoB 2 au format Lua, depuis l'arbre 1_0)."""

from __future__ import annotations

import json
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import arbre_lua
import mise_a_jour as maj

LUA = r"""return {
	tree="1_0",
	-- commentaire
	nodes={
		[4]={
			name="Petit passif",
			stats={
				[1]="+5 to [Strength|Strength]",
				[2]="10% increased \"Life\""
			},
			orbit=2,
			x=-12.5,
			isNotable=true,
		},
		[17]={ name="Vide", stats={} },
	},
	classes={ [1]={ name="Warrior" }, [2]={ name="Ranger" } },
}
"""


def test_table_lua_vers_structure_json() -> None:
    data = json.loads(arbre_lua.arbre_depuis_lua(LUA.encode()))
    assert data["tree"] == "1_0"
    assert data["nodes"]["4"]["stats"] == ["+5 to [Strength|Strength]", '10% increased "Life"']
    assert data["nodes"]["4"]["orbit"] == 2
    assert data["nodes"]["4"]["x"] == -12.5
    assert data["nodes"]["4"]["isNotable"] is True
    assert data["nodes"]["17"]["stats"] == []
    assert [c["name"] for c in data["classes"]] == ["Warrior", "Ranger"]


def test_lua_illisible() -> None:
    with pytest.raises(arbre_lua.ErreurLua):
        arbre_lua.arbre_depuis_lua(b"return { nodes={ [1]= } }")
    with pytest.raises(arbre_lua.ErreurLua):
        arbre_lua.arbre_depuis_lua(b"return { autre=1 }")


def test_lire_arbre_se_rabat_sur_le_lua() -> None:
    demandes = []

    def lire(url: str) -> bytes:
        demandes.append(url)
        if url.endswith("tree.json"):
            raise maj.Echec("404")
        return LUA.encode()

    data = json.loads(maj.lire_arbre("1_0", lire))
    assert "4" in data["nodes"]
    assert demandes == [maj.POB + "TreeData/1_0/tree.json", maj.POB + "TreeData/1_0/tree.lua"]


def test_lire_arbre_sans_json_ni_lua() -> None:
    def lire(url: str) -> bytes:
        raise maj.Echec(f"404 {url}")

    with pytest.raises(maj.Echec, match="tree.json"):
        maj.lire_arbre("1_0", lire)
