#!/usr/bin/env python3
"""Poids de mods de Craft of Exile pour compléter le relevé poe2db.

Craft of Exile (https://www.craftofexile.com/?game=poe2) publie les poids de génération des mods de
PoE 2 dans le fichier de données de son émulateur (`json/poe2/<version>/data.json`, préfixé
`coedata=`) : `classmods` donne, pour chaque classe d'objet, `{id de mod: poids}`, et `mods[].key`
est l'identifiant RePoE du mod. Un poids de 1 y est un marqueur « non mesuré », comme chez poe2db.

Comparaison du 08/11/2026 : les 6 434 poids poe2db sont identiques à ceux de Craft of Exile (même
source, les estimations de Krakenbul). Craft of Exile en connaît 1 311 de plus. Décision de Max
(08/11/2026, carte) : les copier dans le dépôt, avec leur attribution
(`donnees/LICENCE-poids-coe.md`), **seulement pour les mods sans poids chez poe2db**. poe2db reste
la source principale.

    curl -sS -o data.json "https://beta.craftofexile.com/json/poe2/0.5.5.5/data.json"
    curl -sS -o english.json "https://beta.craftofexile.com/json/poe2/0.5.5.5/localization/english.json"
    python3 tools/theorycraft/coe_poids.py --data data.json --langue english.json \\
        --poe2db tools/theorycraft/donnees/poids-poe2db.json \\
        --date 2026-11-08 --out tools/theorycraft/donnees/poids-coe.json

Si un poids connu des deux sources diffère, le poids poe2db est gardé (décision de Max du
20/12/2026 : RePoE d'abord, puis poe2db, puis Craft of Exile en complément) ; les écarts
sont listés dans le fichier de sortie (`differents`) et dans le message final.

Exception : quand les notes officielles d'un patch confirment un changement de fréquence que poe2db
n'a pas encore suivi, le poids de Craft of Exile remplace celui de poe2db (`MAJ_CONFIRMEES`, sortie
`remplace_poe2db`, appliquée par `tools/gamedata/forge_data.py`). On retire l'entrée dès que poe2db
publie les nouveaux poids.

Python 3.11+, bibliothèque standard seulement.
"""

from __future__ import annotations

import argparse
import json
from pathlib import Path

SOURCE = (
    "Craft of Exile (https://www.craftofexile.com/?game=poe2), données de l'émulateur PoE 2 ; "
    "poids estimés par Krakenbul (Prohibited Library)"
)

ARMURES = {
    "Body Armours": "Body_Armours",
    "Boots": "Boots",
    "Gloves": "Gloves",
    "Helmets": "Helmets",
    "Shields": "Shields",
}


def lire_js(chemin: Path):
    """Fichier JSON éventuellement préfixé `nom=` et terminé par `;`."""
    texte = chemin.read_text(encoding="utf-8").strip()
    if not texte.startswith(("{", "[")):
        texte = texte[texte.index("=") + 1 :]
    return json.loads(texte.rstrip(";"))


# 1.0 : Craft of Exile sépare les boucliers en trois classes ; poe2db et Augur gardent les pages
# `Shields_<attributs>` (Tower Shield = force, Crest Shield = force/intelligence, Targe = force/dextérité).
BOUCLIERS = {
    "Tower Shields": "Shields_str",
    "Crest Shields": "Shields_str_int",
    "Targes": "Shields_str_dex",
}


def page_de(classe: str) -> str | None:
    """Nom de page poe2db d'une classe Craft of Exile ; `None` si elle n'en a pas."""
    if classe in BOUCLIERS:
        return BOUCLIERS[classe]
    if "(" in classe:
        nom, attrs = classe[:-1].split(" (")
        if nom not in ARMURES or attrs == "BASE":
            return None  # armures sans attribut, baguettes et bâtons spécialisés
        return f"{ARMURES[nom]}_{attrs.lower().replace('/', '_')}"
    return classe.replace(" ", "_")


# Changements de fréquence confirmés par les notes officielles, que poe2db n'a pas encore suivis :
# page poe2db -> préfixes d'identifiants de mods RePoE.
MAJ_CONFIRMEES = {
    # Notes du patch 1.0.1 (https://pathofexile2.com/community/post/24252, 23/12/2026) :
    # dégâts de feu/froid/foudre/chaos des anneaux « roughly 50% more often », régénération de vie
    # des anneaux et amulettes « 20% less often ».
    "Rings": (
        "FireDamagePercent",
        "ColdDamagePercent",
        "LightningDamagePercent",
        "ChaosDamagePercent",
        "LifeRegeneration",
    ),
    "Amulets": ("LifeRegeneration",),
}


def separer(differents: list) -> tuple[dict, list]:
    """Écarts confirmés par des notes officielles (`{page: {mod: poids Craft of Exile}}`, le poids
    de Craft of Exile remplace celui de poe2db) et écarts restants (le poids poe2db est gardé)."""
    remplace: dict[str, dict] = {}
    restants = []
    for page, mod, w_poe2db, w_coe in differents:
        if mod.startswith(MAJ_CONFIRMEES.get(page, ())):
            remplace.setdefault(page, {})[mod] = w_coe
        else:
            restants.append([page, mod, w_poe2db, w_coe])
    return dict(sorted(remplace.items())), restants


def completer(coe: dict, langue: list, poe2db: dict) -> tuple[dict, int, list]:
    """Pages `{page: {"poids": {mod: poids}}}` des poids que poe2db n'a pas, le nombre de poids
    identiques dans les deux sources, et les écarts `[page, mod, poids poe2db, poids Craft of Exile]`
    (le poids poe2db est gardé)."""
    cle = {str(m["id"]): m["key"] for m in coe["mods"]["entries"]}
    pages: dict[str, dict] = {}
    communs = 0
    differents: list = []
    for c in coe["classes"]["entries"]:
        page = page_de(langue[c["label"]])
        poids_coe = coe["classmods"].get(str(c["id"]), {})
        if page is None or not poids_coe:
            continue
        connus = poe2db["pages"].get(page, {}).get("poids", {})
        ajout = {}
        for id_coe, w in poids_coe.items():
            mod = cle.get(id_coe)
            if mod is None or w <= 1:
                continue
            if mod in connus:
                if connus[mod] != w:
                    differents.append([page, mod, connus[mod], w])
                else:
                    communs += 1
            else:
                ajout[mod] = w
        if ajout:
            pages[page] = {"poids": dict(sorted(ajout.items()))}
    return dict(sorted(pages.items())), communs, sorted(differents)


def principal(argv: list[str] | None = None) -> int:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("--data", type=Path, required=True)
    p.add_argument("--langue", type=Path, required=True)
    p.add_argument("--poe2db", type=Path, required=True)
    p.add_argument("--date", required=True)
    p.add_argument("--version", default="0.5.5.5")
    p.add_argument("--out", type=Path, required=True)
    a = p.parse_args(argv)
    poe2db = json.loads(a.poe2db.read_text(encoding="utf-8"))
    pages, communs, differents = completer(lire_js(a.data), lire_js(a.langue), poe2db)
    remplace, differents = separer(differents)
    sortie = {
        "source": SOURCE,
        "licence": "données tierces, voir LICENCE-poids-coe.md",
        "date_releve": a.date,
        "version_donnees": a.version,
        "communs_identiques": communs,
        "differents_poe2db_garde": differents,
        "remplace_poe2db": remplace,
        "pages": pages,
    }
    a.out.write_text(
        json.dumps(sortie, ensure_ascii=False, indent=1, sort_keys=True) + "\n", encoding="utf-8"
    )
    total = sum(len(v["poids"]) for v in pages.values())
    print(
        f"{a.out} : {total} poids ajoutés sur {len(pages)} pages ; {communs} poids communs identiques ; "
        f"{len(differents)} différents (poids poe2db gardé) ; "
        f"{sum(len(v) for v in remplace.values())} remplacés (notes officielles)"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(principal())
