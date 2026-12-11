"""Lecture de l'arbre passif de Path of Building PoE 2 au format Lua (`TreeData/<version>/tree.lua`).

Depuis l'arbre 1_0 (PoB 2 v0.25.0, 11/12/2026), Path of Building ne publie plus `tree.json`, seulement
`tree.lua` : un littéral de table Lua (`return { nodes={ [123]={ stats={ [1]="…" } } } }`). Ce module
le lit sans interpréteur Lua et rend la même structure que `tree.json` (tables à clés 1..n en listes,
clés numériques en chaînes, comme dans le JSON).

Utilisation : `python tools/gamedata/arbre_lua.py tree.lua > tree.json`.
"""

from __future__ import annotations

import json
import re
import sys
from pathlib import Path

_JETON = re.compile(
    r"""
    \s+|--\[\[.*?\]\]|--[^\n]*                       # blancs et commentaires
    |(?P<chaine>"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*')
    |(?P<nombre>-?(?:0x[0-9a-fA-F]+|(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?))
    |(?P<nom>[A-Za-z_][A-Za-z0-9_]*)
    |(?P<symbole>[{}\[\]=,;])
    """,
    re.VERBOSE | re.DOTALL,
)
_ECHAPPEMENTS = {"n": "\n", "t": "\t", "r": "\r", "\\": "\\", '"': '"', "'": "'", "\n": "\n"}


class ErreurLua(ValueError):
    """Le fichier n'est pas un littéral de table Lua lisible."""


def _chaine(brut: str) -> str:
    corps = brut[1:-1]
    out, i = [], 0
    while i < len(corps):
        c = corps[i]
        if c == "\\" and i + 1 < len(corps):
            n = corps[i + 1]
            if n.isdigit():
                m = re.match(r"\d{1,3}", corps[i + 1 :])
                out.append(chr(int(m.group(0))))
                i += 1 + len(m.group(0))
                continue
            out.append(_ECHAPPEMENTS.get(n, n))
            i += 2
            continue
        out.append(c)
        i += 1
    return "".join(out)


def _jetons(texte: str):
    pos = 0
    while pos < len(texte):
        m = _JETON.match(texte, pos)
        if not m:
            raise ErreurLua(f"caractère inattendu à la position {pos} : {texte[pos:pos + 20]!r}")
        pos = m.end()
        if m.group("chaine") is not None:
            yield ("val", _chaine(m.group("chaine")))
        elif m.group("nombre") is not None:
            t = m.group("nombre")
            v = int(t, 16) if t.lower().startswith(("0x", "-0x")) else float(t)
            yield ("val", int(v) if isinstance(v, float) and v.is_integer() and "." not in t and "e" not in t.lower() else v)
        elif m.group("nom") is not None:
            nom = m.group("nom")
            if nom in ("true", "false", "nil"):
                yield ("val", {"true": True, "false": False, "nil": None}[nom])
            else:
                yield ("nom", nom)
        elif m.group("symbole") is not None:
            yield ("sym", m.group("symbole"))
    yield ("fin", None)


class _Lecteur:
    def __init__(self, texte: str):
        self.j = _jetons(texte)
        self.cour = next(self.j)

    def avancer(self):
        t = self.cour
        self.cour = next(self.j)
        return t

    def attendre(self, sym: str):
        t = self.avancer()
        if t != ("sym", sym):
            raise ErreurLua(f"« {sym} » attendu, trouvé {t!r}")

    def valeur(self):
        if self.cour == ("sym", "{"):
            return self.table()
        genre, v = self.avancer()
        if genre != "val":
            raise ErreurLua(f"valeur attendue, trouvé {v!r}")
        return v

    def table(self):
        self.attendre("{")
        cles: list = []
        valeurs: list = []
        suivant = 1
        while self.cour != ("sym", "}"):
            if self.cour == ("sym", "["):
                self.avancer()
                cle = self.valeur()
                self.attendre("]")
                self.attendre("=")
            elif self.cour[0] == "nom":
                cle = self.avancer()[1]
                self.attendre("=")
            else:
                cle = suivant
                suivant += 1
            cles.append(cle)
            valeurs.append(self.valeur())
            if self.cour in (("sym", ","), ("sym", ";")):
                self.avancer()
        self.attendre("}")
        if cles and cles == list(range(1, len(cles) + 1)):
            return valeurs
        if not cles:
            return []
        return {str(k) if not isinstance(k, str) else k: v for k, v in zip(cles, valeurs)}


def lire_lua(texte: str):
    """Valeur du littéral de table Lua `texte` (précédé ou non de `return`)."""
    texte = texte.lstrip("﻿").strip()
    if texte.startswith("return"):
        texte = texte[len("return") :]
    lecteur = _Lecteur(texte)
    v = lecteur.valeur()
    if lecteur.cour[0] != "fin":
        raise ErreurLua(f"contenu après la table : {lecteur.cour!r}")
    return v


def arbre_depuis_lua(contenu: bytes) -> bytes:
    """`tree.lua` de PoB 2 -> contenu équivalent à `tree.json` (octets UTF-8)."""
    data = lire_lua(contenu.decode("utf-8-sig"))
    if not isinstance(data, dict) or not isinstance(data.get("nodes"), dict):
        raise ErreurLua("tree.lua : table « nodes » absente")
    return json.dumps(data, ensure_ascii=False).encode("utf-8")


if __name__ == "__main__":
    sys.stdout.buffer.write(arbre_depuis_lua(Path(sys.argv[1]).read_bytes()))
