#!/usr/bin/env python3
"""Données embarquées par Forge (`crates/poe2-core/data/forge.json.gz`).

Réunit dans un seul fichier compressé :

- les mods tirables des domaines `item`, `misc` (joyaux) et `flask` (flasques, charmes), hors Essence,
  de `tables/mods.json` ;
- les mods de Désécration des liches (domaine `desecrated`, identifiants `AbyssMod…` étiquetés
  `ulaman_mod`, `amanamu_mod` ou `kurgal_mod`), avec leurs étiquettes ;
- les mods de Breach de l'Altered Collarbone (domaine `desecrated`, étiquette de tirage
  `breach_desecration`) ;
- les mods « Conquerors » (domaine `conquerors`, 1.0), posés seulement par le Reforge d'un Bloodmark
  (Bloodvial) ;
- les bases de `tables/bases.json` ;
- le relevé de poids poe2db de `tools/theorycraft/donnees/poids-poe2db.json` (estimations de
  Krakenbul, CC BY-NC-SA 3.0 : l'attribution suit ces données, voir `crates/poe2-core/data/README.md`) ;
- en complément (`--complement`), les poids Craft of Exile des mods que poe2db n'a pas mesurés
  (`tools/theorycraft/donnees/poids-coe.json`, voir `LICENCE-poids-coe.md`) ;
- avec `--reportes`, les poids repris d'un ancien identifiant pour des mods déplacés à la 1.0
  (`tools/theorycraft/donnees/poids-reportes.json`, nouvel id -> ancien id) ;
- avec `--essences`, les mods possibles de chaque Essence et de chaque Alloy par classe d'objet
  (`tools/theorycraft/donnees/essences-coe.json`, Craft of Exile). Ces mods sont gardés même quand ils
  ne sont pas tirables (mods réservés aux Essences et aux Alloys).

Ordre des sources de poids (décision de Max du 20/12/2026) : RePoE d'abord (ses poids PoE 2 valent
0 ou 1 : un mod à 0 n'est jamais tirable, quel que soit le poids des autres sources), puis poe2db, puis
Craft of Exile pour les mods que poe2db ne pèse pas.

Seuls les champs lus par `poe2_core::forge::donnees` sont gardés. La sortie est déterministe
(JSON canonique, gzip sans date) : deux exécutions sur les mêmes entrées donnent les mêmes octets.

Utilisation :

    python tools/gamedata/forge_data.py --tables var/gamedata/tables \\
        --poids tools/theorycraft/donnees/poids-poe2db.json \\
        --complement tools/theorycraft/donnees/poids-coe.json \\
        --essences tools/theorycraft/donnees/essences-coe.json \\
        --out crates/poe2-core/data/forge.json.gz

Python 3.11+, bibliothèque standard seulement.
"""

from __future__ import annotations

import argparse
import gzip
import json
from pathlib import Path

SCHEMA = 1
CHAMPS_MOD = (
    "id",
    "nom",
    "domaine",
    "slot",
    "groupe",
    "groupes",
    "type",
    "niveau",
    "texte",
    "spawn",
    "essence_seulement",
    "tags",
)
# Étiquettes des trois liches : un mod de Désécration en porte une (Omens of the Sovereign, Liege et
# Blackblooded).
LICHES = ("ulaman_mod", "amanamu_mod", "kurgal_mod")


def liche(m: dict) -> str | None:
    """Étiquette de liche d'un mod abyssal : celle de ses étiquettes implicites, sinon (mods ajoutés à
    la 1.0, sans étiquette implicite) celle de son nom d'affixe (« of Kurgal », « Amanamu's »), sinon
    celle de son tirage."""
    if m["domaine"] != "desecrated" or not m["id"].startswith("AbyssMod"):
        return None
    for t in m.get("tags", []):
        if t in LICHES:
            return t
    for t in LICHES:
        if t.removesuffix("_mod") in m.get("nom", "").lower():
            return t
    for s in m["spawn"]:
        if s["tag"] in LICHES and s["weight"] > 0:
            return s["tag"]
    return None


def completer_liche(m: dict) -> dict:
    """Ajoute l'étiquette de liche à un mod abyssal qui ne la porte pas (RePoE 1.0.0.4)."""
    t = liche(m)
    if t is None or t in m.get("tags", []):
        return m
    return {**m, "tags": [*m.get("tags", []), t]}


def desecration(m: dict) -> bool:
    """Mod de Désécration d'une liche, posable sur un objet par un os abyssal."""
    # les mods abyssaux des joyaux (`AbyssModJewel…`) n'appartiennent à aucune liche
    return (
        m["domaine"] == "desecrated"
        and m["id"].startswith("AbyssMod")
        and (
            any(t in LICHES for t in m.get("tags", []))
            or m["id"].startswith("AbyssModJewel")
        )
        and any(s["weight"] > 0 for s in m["spawn"])
    )


def breach(m: dict) -> bool:
    """Mod « otherworldly » de Breach (`GenesisTree…`, étiquette `breach_desecration`) : proposé
    à la révélation d'un objet désécré par un Altered Collarbone."""
    return m["domaine"] == "desecrated" and any(
        s["tag"] == "breach_desecration" and s["weight"] > 0 for s in m["spawn"]
    )


def conquerant(m: dict) -> bool:
    """Mod « Conquerors » tirable (Reforge d'un Bloodmark)."""
    return m["domaine"] == "conquerors" and any(s["weight"] > 0 for s in m["spawn"])


CHAMPS_BASE = ("id", "nom", "classe", "tags", "niveau_drop")


def construire(
    mods: dict,
    bases: dict,
    releve: dict,
    source: dict,
    complement: dict | None = None,
    essences: dict | None = None,
    reportes: dict | None = None,
    flux: dict | None = None,
) -> dict:
    liste = essences["essences"] if essences else []
    cibles = {m for e in liste for ms in e["cibles"].values() for m in ms}
    connus = {m["id"] for m in mods["mods"]}
    if absents := sorted(cibles - connus):
        raise ValueError(f"mods garantis absents des tables : {', '.join(absents)}")
    garde = [
        {k: m[k] for k in CHAMPS_MOD if k in m and (k != "tags" or desecration(m))}
        for m in map(completer_liche, mods["mods"])
        if m["id"] in cibles
        or desecration(m)
        or breach(m)
        or conquerant(m)
        or (
            m["domaine"] in ("item", "misc", "flask")
            and not m.get("essence_seulement")
            and any(s["weight"] > 0 for s in m["spawn"])
        )
    ]
    if complement and (remplace := complement.get("remplace_poe2db")):
        # Poids confirmés par des notes officielles que poe2db n'a pas encore suivis
        # (`MAJ_CONFIRMEES` de tools/theorycraft/coe_poids.py).
        pages = {p: {**v, "poids": dict(v.get("poids", {}))} for p, v in releve["pages"].items()}
        for page, poids in remplace.items():
            pages.setdefault(page, {"poids": {}})["poids"].update(poids)
        releve = {**releve, "pages": pages}
        complement = {k: v for k, v in complement.items() if k != "remplace_poe2db"}
    sortie = {
        "schema": SCHEMA,
        "repoe_version": source.get("version_repoe", ""),
        "mods": {
            "schema": mods["schema"],
            "mods": sorted(garde, key=lambda m: m["id"]),
        },
        "bases": {
            "schema": bases["schema"],
            "bases": sorted(
                ({k: b[k] for k in CHAMPS_BASE if k in b} for b in bases["bases"]),
                key=lambda b: b["id"],
            ),
        },
        "releve": {**releve, "complement": complement} if complement else releve,
    }
    if reportes:
        # un mod reporté doit exister dans les tables, et son ancien identifiant dans le relevé
        absents = sorted(set(reportes["mods"]) - connus)
        if absents:
            raise ValueError(f"mods reportés absents des tables : {', '.join(absents)}")
        sortie["releve"] = {**sortie["releve"], "reportes": reportes}
    if liste:
        sortie["essences"] = liste
    if flux:
        # mods de résistance équivalents des Fluxes : cases inconnues des tables vidées
        ids = {m["id"] for m in garde}
        sortie["flux"] = [[x if x in ids else None for x in ligne] for ligne in flux["lignes"]]
    return sortie


def ecrire(donnees: dict, sortie: Path) -> None:
    texte = json.dumps(
        donnees, ensure_ascii=False, sort_keys=True, separators=(",", ":")
    )
    sortie.parent.mkdir(parents=True, exist_ok=True)
    with (
        sortie.open("wb") as f,
        gzip.GzipFile(
            filename="", mode="wb", fileobj=f, mtime=0, compresslevel=9
        ) as gz,
    ):
        gz.write(texte.encode("utf-8"))


def principal(argv: list[str] | None = None) -> int:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("--tables", type=Path, required=True)
    p.add_argument("--poids", type=Path, required=True)
    p.add_argument(
        "--complement",
        type=Path,
        help="poids Craft of Exile des mods sans poids poe2db (tools/theorycraft/donnees/poids-coe.json)",
    )
    p.add_argument(
        "--essences",
        type=Path,
        help="mod garanti de chaque Essence par classe (tools/theorycraft/donnees/essences-coe.json)",
    )
    p.add_argument(
        "--reportes",
        type=Path,
        help="poids repris d'un ancien identifiant (tools/theorycraft/donnees/poids-reportes.json)",
    )
    p.add_argument(
        "--flux",
        type=Path,
        help="résistances équivalentes des Fluxes (tools/theorycraft/donnees/flux-coe.json)",
    )
    p.add_argument("--out", type=Path, required=True)
    a = p.parse_args(argv)
    lire = lambda chemin: json.loads(chemin.read_text(encoding="utf-8"))
    donnees = construire(
        lire(a.tables / "mods.json"),
        lire(a.tables / "bases.json"),
        lire(a.poids),
        lire(a.tables / "source.json"),
        lire(a.complement) if a.complement else None,
        lire(a.essences) if a.essences else None,
        lire(a.reportes) if a.reportes else None,
        lire(a.flux) if a.flux else None,
    )
    ecrire(donnees, a.out)
    print(
        f"{a.out} : {len(donnees['mods']['mods'])} mods, {len(donnees['bases']['bases'])} bases, "
        f"{len(donnees['releve']['pages'])} pages de poids, {len(donnees.get('essences', []))} Essences, "
        f"RePoE {donnees['repoe_version']}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(principal())
