#!/usr/bin/env python3
"""Contrôle des données de Forge PoE 2 contre Craft of Exile et poe2db, avec rapport Markdown.

Fait partie du « Check maj » (voir `docs/data/check-maj.md`). Après une mise à jour des données
(`mise_a_jour.py`), compare ce qu'Augur embarque (`crates/poe2-core/data/forge.json.gz` et le
catalogue de monnaies de la Forge) à deux sources de référence :

- **Craft of Exile** (fichier de données de l'émulateur, `json/poe2/<version>/data.json`) :
  1. *poids* : par page de classe, poids d'Augur (relevé poe2db + complément Craft of Exile + poids
     reportés) contre ceux de l'émulateur ; poids différents, mods pondérés d'un seul côté ;
  2. *mods* : identifiants RePoE tirables (préfixes et suffixes d'objet, Désécration comprise)
     connus d'un seul côté : un mod que RePoE donne mais que la Forge écarte, ou l'inverse ;
  3. *Essences et Alloys* : Essences de l'émulateur absentes d'Augur, classes d'objet de Craft of
     Exile qu'Augur ne relie à aucune classe RePoE, cibles d'Augur posées sur une classe qui n'a
     aucune base dans la Forge (le cas des boucliers séparés en trois classes à la 1.0) ;
  4. *composants de craft* : monnaies, os, catalyseurs, Omens… de l'émulateur absents du catalogue
     de la Forge et pas encore examinés (`composants-coe-vus.json`) : un nouveau composant à
     modéliser ou à écarter, à proposer à Max ;
  5. *pages* propres à Craft of Exile qu'aucune base d'Augur n'utilise.
- **poe2db** (pages « Modifiers » de chaque classe, téléchargées par `poe2db_poids.py telecharger`,
  une page toutes les 6 s) : poids publiés contre ceux d'Augur et ceux de Craft of Exile, et mods
  listés par poe2db sans équivalent RePoE.

Le contrôle ne modifie rien dans le dépôt. Une correction (classe renommée, poids à reprendre…)
se fait dans les outils de données, puis `mise_a_jour.py` régénère les fichiers.

Utilisation (depuis la racine du dépôt) :

    python tools/gamedata/controle_sources.py --coe-data data.json --coe-langue english.json \\
        [--poe2db-cache var/poe2db --repoe-mods mods.min.json] [--out rapport.md]

`mise_a_jour.py --coe` le lance de lui-même et ajoute ce rapport au sien (`--poe2db-controle`
y ajoute poe2db). Code de sortie : 0 sans écart, 1 s'il y en a.

Python 3.11+, bibliothèque standard seulement.
"""

from __future__ import annotations

import argparse
import gzip
import json
import re
import sys
from collections import defaultdict
from pathlib import Path

ICI = Path(__file__).resolve().parent
RACINE = ICI.parents[1]
THEORYCRAFT = RACINE / "tools" / "theorycraft"
sys.path[:0] = [str(ICI), str(THEORYCRAFT)]

import coe_essences  # noqa: E402
import coe_poids  # noqa: E402

FORGE = RACINE / "crates" / "poe2-core" / "data" / "forge.json.gz"
CATALOGUE = RACINE / "crates" / "poe2-core" / "src" / "forge"
VUS = ICI / "composants-coe-vus.json"

PREFIXE, SUFFIXE, DOMAINE_OBJET = 1, 2, 1
# Champ `influence` des groupes de mods de l'émulateur : 6 = aucune ; 0 et 1 = quelques mods « Uber » ;
# 1009 = mods de sbires ; 1000 = Désécration des liches ; 1010 = Breach. Toute autre valeur (1002-1007
# « …Influence… », 1011 « Conquerors… » en 1.0) est une famille de mods à part, comptée à part.
INFLUENCES_COMMUNES = {0, 1, 6, 1000, 1009, 1010}
# Au-delà, une liste du rapport est coupée (le total reste donné).
LISTE_MAX = 25


# --- Lecture des sources ----------------------------------------------------


def poids_augur(forge: dict) -> dict[str, dict[str, int]]:
    """Poids effectifs de la Forge par page : relevé poe2db, puis complément Craft of Exile, puis
    poids reportés d'un ancien identifiant (même ordre que `forge::donnees`)."""
    releve = forge["releve"]
    complement = (releve.get("complement") or {}).get("pages", {})
    reportes = (releve.get("reportes") or {}).get("mods", {})
    pages: dict[str, dict[str, int]] = {}
    for nom in set(releve["pages"]) | set(complement):
        p = dict(complement.get(nom, {}).get("poids", {}))
        p.update(releve["pages"].get(nom, {}).get("poids", {}))
        for nouveau, ancien in reportes.items():
            if nouveau not in p and ancien in p:
                p[nouveau] = p[ancien]
        pages[nom] = p
    return pages


def influences(coe: dict) -> dict[str, int]:
    """Identifiant RePoE -> champ `influence` de son groupe (préfixes et suffixes d'objet)."""
    groupes = {g["id"]: g for g in coe["modgroups"]["entries"]}
    out = {}
    for m in coe["mods"]["entries"]:
        g = groupes.get(m["group"])
        if g and g["domain"] == DOMAINE_OBJET and g["type"] in (PREFIXE, SUFFIXE):
            out[m["key"]] = g["influence"]
    return out


def poids_coe(coe: dict, langue: list) -> dict[str, dict[str, int]]:
    """Poids mesurés (> 1) de l'émulateur par page poe2db (`coe_poids.page_de`)."""
    cle = {str(m["id"]): m["key"] for m in coe["mods"]["entries"]}
    pages: dict[str, dict[str, int]] = {}
    for c in coe["classes"]["entries"]:
        page = coe_poids.page_de(langue[c["label"]])
        poids = coe["classmods"].get(str(c["id"]), {})
        if page is None or not poids:
            continue
        p = pages.setdefault(page, {})
        for id_coe, w in poids.items():
            mod = cle.get(id_coe)
            if mod is not None and w > 1:
                p.setdefault(mod, w)
    return pages


def mods_coe(coe: dict) -> tuple[set[str], dict[int, list[str]]]:
    """Identifiants RePoE des préfixes et suffixes d'objet que l'émulateur tire sur au moins une
    classe (poids non nul), Désécration et Breach comprises ; et les autres familles par valeur
    d'`influence`."""
    cle = {str(m["id"]): m["key"] for m in coe["mods"]["entries"]}
    tires = {cle[k] for poids in coe["classmods"].values() for k, w in poids.items() if w > 0 and k in cle}
    out: set[str] = set()
    autres: dict[int, list[str]] = defaultdict(list)
    for mod, i in influences(coe).items():
        if mod not in tires:
            continue
        if i in INFLUENCES_COMMUNES:
            out.add(mod)
        else:
            autres[i].append(mod)
    return out, {i: sorted(v) for i, v in sorted(autres.items())}


def nom_famille(ids: list[str]) -> str:
    """« TimeInfluence… », « Conquerors… » : début commun des identifiants d'une famille."""
    mots = [re.findall(r"[A-Z][a-z]+", i)[:2] for i in ids]
    premier = mots[0] if mots else []
    commun = []
    for k, mot in enumerate(premier):
        if all(len(m) > k and m[k] == mot for m in mots):
            commun.append(mot)
        else:
            break
    return "".join(commun) + "…" if commun else "?"


def mods_augur(forge: dict) -> set[str]:
    """Mods d'objet tirables de la Forge (domaines `item`, `desecrated` et `conquerors`, poids de tirage
    non nul, hors mods réservés aux Essences)."""
    return {
        m["id"]
        for m in forge["mods"]["mods"]
        if m.get("domaine") in ("item", "desecrated", "conquerors")
        and not m.get("essence_seulement")
        and any(s["weight"] > 0 for s in m.get("spawn", []))
    }


def noms_catalogue(dossier: Path) -> set[str]:
    """Chaînes littérales du code de la Forge : noms anglais des monnaies, os et Omens gérés."""
    noms: set[str] = set()
    for f in sorted(dossier.rglob("*.rs")):
        noms.update(re.findall(r'"([^"\\]{3,80})"', f.read_text(encoding="utf-8")))
    return noms


def composants_coe(coe: dict, langue: list) -> list[tuple[str, str]]:
    """(rubrique, nom d'objet) des méthodes de craft et des Omens de l'émulateur."""
    items = coe["items"]
    entrees, index = items["entries"], items["index"]

    def nom(item, libelle=None) -> str | None:
        i = index.get(str(item))
        if i is not None:
            return langue[entrees[i]["label"]]
        # objet donné par son chemin (Recombinators) : le libellé de l'entrée
        return libelle if isinstance(libelle, str) and libelle else None

    out: list[tuple[str, str]] = []

    def parcourir(elements, rubrique: str) -> None:
        for e in elements:
            if not isinstance(e, dict):
                continue
            if e.get("handler") and e.get("item") is not None:
                n = nom(e["item"], e.get("label"))
                if n:
                    out.append((rubrique, n))
            if isinstance(e.get("elements"), list):
                parcourir(e["elements"], rubrique)

    for groupe in coe["methods"]["crafting"]:
        rubrique = groupe.get("label") if isinstance(groupe.get("label"), str) else "?"
        if groupe.get("handler") and groupe.get("item") is not None and nom(groupe["item"]):
            out.append((rubrique, nom(groupe["item"])))
        parcourir(groupe.get("elements") or [], rubrique)
    for o in coe["methods"]["omens"]["entries"]:
        n = nom(o["item"])
        if n:
            out.append(("Omens", n))
    vus, uniques = set(), []
    for r, n in out:
        if n not in vus:
            vus.add(n)
            uniques.append((r, n))
    return uniques


def poids_poe2db(cache: Path, repoe_mods: dict) -> dict[str, dict[str, int]]:
    """Poids publiés par poe2db par page, rapprochés des identifiants RePoE, et mods non
    rapprochés (clé spéciale `_non_rapproches`)."""
    import poe2db_poids

    idx = poe2db_poids.index_repoe(repoe_mods)
    pages: dict[str, dict[str, int]] = {}
    non_rapproches: dict[str, int] = {}
    for f in sorted(cache.glob("*.html")):
        if f.stem == "Modifiers":
            continue
        res = poe2db_poids.poids_page(f.read_text(encoding="utf-8"), repoe_mods, idx)
        pages[f.stem] = res["poids"]
        if res["non_rapproches"]:
            non_rapproches[f.stem] = len(res["non_rapproches"])
    pages["_non_rapproches"] = non_rapproches  # type: ignore[assignment]
    return pages


# --- Comparaisons -----------------------------------------------------------


def comparer_poids(a: dict[str, dict[str, int]], b: dict[str, dict[str, int]], pages=None) -> dict:
    """Poids de `a` contre `b` sur les pages communes (ou `pages`)."""
    communes = sorted(pages if pages is not None else set(a) & set(b))
    res = {"identiques": 0, "differents": [], "a_seul": [], "b_seul": [], "pages": len(communes)}
    for page in communes:
        pa, pb = a.get(page, {}), b.get(page, {})
        for mod in sorted(set(pa) | set(pb)):
            if mod in pa and mod in pb:
                if pa[mod] == pb[mod]:
                    res["identiques"] += 1
                else:
                    res["differents"].append((page, mod, pa[mod], pb[mod]))
            elif mod in pa:
                res["a_seul"].append((page, mod, pa[mod]))
            else:
                res["b_seul"].append((page, mod, pb[mod]))
    return res


def controle_essences(forge: dict, coe: dict, langue: list) -> dict:
    classes_bases = {b["classe"] for b in forge["bases"]["bases"]}
    avec_essence = set()
    for parclasse in coe["essences"]["byessences"].values():
        avec_essence.update(k for k, v in parclasse.items() if v)
    # une classe Craft of Exile peut porter plusieurs libellés (Grasping Mail = armures de corps)
    libelles: dict[str, set[str]] = defaultdict(set)
    for c in coe["classes"]["entries"]:
        libelles[str(c["class"])].add(langue[c["label"]].split(" (")[0])
    non_relies = sorted(
        " / ".join(sorted(libelles[k]))
        for k in avec_essence
        if k in libelles and not libelles[k] & set(coe_essences.CLASSES)
    )
    liste_coe, _ = coe_essences.essences(coe, langue)
    noms_augur = {e["nom"] for e in forge["essences"]}
    absentes = sorted(e["nom"] for e in liste_coe if e["nom"] not in noms_augur)
    orphelines = sorted(
        {(e["nom"], cl) for e in forge["essences"] for cl in e["cibles"] if cl not in classes_bases}
    )
    return {"non_relies": non_relies, "absentes": absentes, "orphelines": orphelines}


def pages_inutilisees(coe_pages: dict, forge: dict) -> list[str]:
    """Pages de l'émulateur qu'aucune base de la Forge ne lit (ni page de classe, ni page propre)."""
    noms_bases = {b["nom"].replace(" ", "_") for b in forge["bases"]["bases"]}
    augur = set(forge["releve"]["pages"]) | set(
        (forge["releve"].get("complement") or {}).get("pages", {})
    )
    return sorted(
        p for p, poids in coe_pages.items() if poids and p not in augur and p not in noms_bases
    )


def lire_vus(chemin: Path) -> dict[str, str]:
    if not chemin.exists():
        return {}
    d = json.loads(chemin.read_text(encoding="utf-8"))
    return {c["nom"]: c["decision"] for c in d["composants"]}


# --- Rapport ----------------------------------------------------------------


def _liste(lignes: list[str]) -> list[str]:
    out = [f"- {x}" for x in lignes[:LISTE_MAX]]
    if len(lignes) > LISTE_MAX:
        out.append(f"- … et {len(lignes) - LISTE_MAX} autres")
    return out


def rapport(
    forge: dict,
    coe: dict,
    langue: list,
    version_coe: str,
    catalogue: set[str],
    vus: dict[str, str],
    poe2db: dict | None = None,
) -> tuple[str, list[str]]:
    """Rapport Markdown et liste des points d'attention."""
    attention: list[str] = []
    l: list[str] = []
    tirables = mods_augur(forge)
    # un poids de page ne compte que pour un mod que la Forge peut tirer (RePoE le permet)
    pa = {p: {m: w for m, w in v.items() if m in tirables} for p, v in poids_augur(forge).items()}
    pc = poids_coe(coe, langue)

    # 1. poids
    cp = comparer_poids(pa, pc)
    l += ["### Poids des mods (Augur contre Craft of Exile)", ""]
    l.append(
        f"{cp['pages']} pages communes : {cp['identiques']} poids identiques, "
        f"{len(cp['differents'])} différents, {len(cp['a_seul'])} pondérés chez Augur seulement, "
        f"{len(cp['b_seul'])} chez Craft of Exile seulement."
    )
    l.append("")
    if cp["differents"]:
        attention.append(f"{len(cp['differents'])} poids diffèrent de Craft of Exile")
        l += ["**Poids différents** (page, mod : Augur → Craft of Exile)", ""]
        l += _liste([f"{p} `{m}` : {a} → {b}" for p, m, a, b in cp["differents"]])
        l.append("")
    if cp["b_seul"]:
        attention.append(f"{len(cp['b_seul'])} poids de Craft of Exile absents d'Augur")
        l += ["**Pondérés chez Craft of Exile seulement** (page, mod, poids)", ""]
        l += _liste([f"{p} `{m}` : {w}" for p, m, w in cp["b_seul"]])
        l.append("")
    if cp["a_seul"]:
        l += [
            "**Pondérés chez Augur seulement** (relevé poe2db plus ancien, ou mod retiré de "
            "l'émulateur)",
            "",
        ]
        l += _liste([f"{p} `{m}` : {w}" for p, m, w in cp["a_seul"]])
        l.append("")
    inutil = pages_inutilisees(pc, forge)
    if inutil:
        attention.append(f"{len(inutil)} page(s) de Craft of Exile lue(s) par aucune base d'Augur")
        l += ["**Pages de Craft of Exile qu'aucune base d'Augur ne lit**", ""]
        l += _liste([f"`{p}` ({len(pc[p])} poids)" for p in inutil])
        l.append("")

    # 2. mods
    ma, (mc, familles) = tirables, mods_coe(coe)
    a_part = {m for ids in familles.values() for m in ids}
    seuls_coe, seuls_augur = sorted(mc - ma), sorted(ma - mc - a_part)
    l += ["### Mods d'objet (identifiants RePoE)", ""]
    l.append(
        f"{len(ma & mc)} mods communs, {len(seuls_coe)} chez Craft of Exile seulement, "
        f"{len(seuls_augur)} chez Augur seulement, {len(a_part)} dans des familles à part."
    )
    l.append("")
    if seuls_coe:
        l += ["**Chez Craft of Exile seulement** (souvent un mod d'une autre version du jeu)", ""]
        l += _liste([f"`{m}`" for m in seuls_coe])
        l.append("")
    if seuls_augur:
        l += ["**Chez Augur seulement** (RePoE plus récent que l'émulateur, ou mod non tirable)", ""]
        l += _liste([f"`{m}`" for m in seuls_augur])
        l.append("")

    if familles:
        l += [
            "**Familles de mods posées par une mécanique à part** (influence de l'émulateur : famille, "
            "mods, dont gérés par la Forge)",
            "",
        ]
        for i, ids in familles.items():
            geres = len(set(ids) & ma)
            l.append(f"- {i} : {nom_famille(ids)} {len(ids)} mods, {geres} gérés")
            if geres == 0:
                attention.append(
                    f"famille de mods {nom_famille(ids)} ({len(ids)} mods) non gérée par la Forge, à proposer à Max"
                )
        l.append("")

    # 3. Essences
    ce = controle_essences(forge, coe, langue)
    l += ["### Essences et Alloys", ""]
    if not any(ce.values()):
        l += ["Aucun écart.", ""]
    if ce["non_relies"]:
        attention.append(
            "classes de Craft of Exile avec Essences non reliées à RePoE : " + ", ".join(ce["non_relies"])
        )
        l += ["**Classes de Craft of Exile non reliées à une classe RePoE** (`coe_essences.CLASSES`)", ""]
        l += _liste(ce["non_relies"])
        l.append("")
    if ce["orphelines"]:
        attention.append(f"{len(ce['orphelines'])} cible(s) d'Essence sur une classe sans base")
        l += ["**Cibles d'Essence sur une classe qui n'a aucune base dans la Forge**", ""]
        l += _liste([f"{n} → {c}" for n, c in ce["orphelines"]])
        l.append("")
    if ce["absentes"]:
        attention.append(f"{len(ce['absentes'])} Essence(s) de Craft of Exile absente(s) d'Augur")
        l += ["**Essences de Craft of Exile absentes d'Augur**", ""]
        l += _liste(ce["absentes"])
        l.append("")

    # 4. composants
    comp = composants_coe(coe, langue)
    noms_essences = {e["nom"] for e in forge["essences"]}
    geres = [n for _, n in comp if n in catalogue or n in noms_essences]
    ecartes = [(r, n) for r, n in comp if n not in geres and n in vus]
    nouveaux = [(r, n) for r, n in comp if n not in geres and n not in vus]
    l += ["### Composants de craft", ""]
    l.append(
        f"{len(comp)} composants dans l'émulateur : {len(geres)} gérés par la Forge, "
        f"{len(ecartes)} déjà examinés et non gérés, {len(nouveaux)} nouveaux."
    )
    l.append("")
    if nouveaux:
        attention.append(
            f"{len(nouveaux)} composant(s) de craft nouveau(x) à proposer à Max : "
            + ", ".join(n for _, n in nouveaux[:8])
            + (" …" if len(nouveaux) > 8 else "")
        )
        l += ["**Nouveaux, ni gérés ni examinés** (à proposer à Max, puis à noter dans `composants-coe-vus.json`)", ""]
        l += _liste([f"{n} ({r})" for r, n in nouveaux])
        l.append("")
    if ecartes:
        l += ["<details><summary>Déjà examinés, non gérés</summary>", ""]
        l += [f"- {n} ({r}) : {vus[n]}" for r, n in ecartes]
        l += ["", "</details>", ""]

    # 5. poe2db
    if poe2db is not None:
        nr = poe2db.pop("_non_rapproches", {})
        l += ["### poe2db", ""]
        avec = {p: v for p, v in poe2db.items() if v}
        cpa = comparer_poids(pa, avec)
        cpc = comparer_poids(pc, avec)
        l.append(
            f"{len(poe2db)} pages lues, {len(avec)} avec des poids publiés "
            f"({sum(len(v) for v in avec.values())} poids)."
        )
        l += [
            "",
            "| Comparaison | Pages | Identiques | Différents | Seulement à gauche | Seulement poe2db |",
            "|---|---:|---:|---:|---:|---:|",
            f"| Augur / poe2db | {cpa['pages']} | {cpa['identiques']} | {len(cpa['differents'])} | "
            f"{len(cpa['a_seul'])} | {len(cpa['b_seul'])} |",
            f"| Craft of Exile / poe2db | {cpc['pages']} | {cpc['identiques']} | {len(cpc['differents'])} | "
            f"{len(cpc['a_seul'])} | {len(cpc['b_seul'])} |",
            "",
        ]
        if cpa["differents"]:
            attention.append(f"{len(cpa['differents'])} poids d'Augur diffèrent de poe2db")
            l += ["**Augur contre poe2db : poids différents** (page, mod : Augur → poe2db)", ""]
            l += _liste([f"{p} `{m}` : {a} → {b}" for p, m, a, b in cpa["differents"]])
            l.append("")
        if cpa["b_seul"]:
            attention.append(f"{len(cpa['b_seul'])} poids de poe2db absents d'Augur")
            l += ["**Pondérés chez poe2db seulement**", ""]
            l += _liste([f"{p} `{m}` : {w}" for p, m, w in cpa["b_seul"]])
            l.append("")
        if nr:
            total = sum(nr.values())
            l += [
                f"{total} mod(s) de poe2db sans équivalent RePoE (nom, niveau, familles) : "
                + ", ".join(f"{p} {n}" for p, n in sorted(nr.items())[:12])
                + (" …" if len(nr) > 12 else ""),
                "",
            ]

    tete = [
        "## Contrôle Craft of Exile et poe2db",
        "",
        f"Craft of Exile : données de l'émulateur {version_coe}. RePoE d'Augur : "
        f"{forge.get('repoe_version', '?')}. Relevé poe2db embarqué : "
        f"{forge['releve'].get('date_releve', '?')}."
        + (" poe2db relu pour ce contrôle." if poe2db is not None else " poe2db non relu (`--poe2db-controle`)."),
        "",
    ]
    if attention:
        tete += ["**Points d'attention**", ""] + [f"- {a}" for a in attention] + [""]
    else:
        tete += ["Aucun écart.", ""]
    return "\n".join(tete + l).rstrip() + "\n", attention


def controler(
    forge_chemin: Path,
    coe_data: Path,
    coe_langue: Path,
    version_coe: str = "?",
    poe2db_cache: Path | None = None,
    repoe_mods: Path | None = None,
    catalogue: Path = CATALOGUE,
    vus: Path = VUS,
) -> tuple[str, list[str]]:
    forge = json.loads(gzip.decompress(forge_chemin.read_bytes()))
    coe, langue = coe_poids.lire_js(coe_data), coe_poids.lire_js(coe_langue)
    p2 = None
    if poe2db_cache is not None:
        if repoe_mods is None:
            raise ValueError("--repoe-mods est requis avec --poe2db-cache")
        p2 = poids_poe2db(poe2db_cache, json.loads(repoe_mods.read_text(encoding="utf-8")))
    return rapport(forge, coe, langue, version_coe, noms_catalogue(catalogue), lire_vus(vus), p2)


def principal(argv: list[str] | None = None) -> int:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("--forge", type=Path, default=FORGE)
    p.add_argument("--coe-data", type=Path, required=True)
    p.add_argument("--coe-langue", type=Path, required=True)
    p.add_argument("--coe-version", default="?")
    p.add_argument("--poe2db-cache", type=Path, help="pages poe2db (poe2_poids.py telecharger)")
    p.add_argument("--repoe-mods", type=Path, help="mods.min.json de RePoE (avec --poe2db-cache)")
    p.add_argument("--vus", type=Path, default=VUS)
    p.add_argument("--out", type=Path)
    a = p.parse_args(argv)
    texte, attention = controler(
        a.forge, a.coe_data, a.coe_langue, a.coe_version, a.poe2db_cache, a.repoe_mods, vus=a.vus
    )
    if a.out:
        a.out.parent.mkdir(parents=True, exist_ok=True)
        a.out.write_text(texte, encoding="utf-8")
    else:
        print(texte)
    for x in attention:
        print(f"ATTENTION : {x}", file=sys.stderr)
    return 1 if attention else 0


if __name__ == "__main__":
    raise SystemExit(principal())
