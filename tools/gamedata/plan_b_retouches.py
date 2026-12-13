"""Retouches locales de RePoE et PyPoE pour le plan B (export PoE 2 fait par nous).

Lancé par `plan_b_repoe.sh` dans l'environnement Python du dossier de travail (PyPoE installé), sur les
clones `repoe/` et `PyPoE/` de repoe-fork. Rien n'est poussé chez eux. Chaque retouche est idempotente.

Pourquoi (sortie de la 1.0, 11/12/2026, jeu 1.0.0.1) : repoe-fork n'avait pas encore publié l'export
1.0 et la description des tables de PyPoE datait de la 0.5 (« row size 56 vs real size 44 »).

1. Description des tables régénérée depuis poe-tool-dev/dat-schema (mis à jour pour 1.0.0.1), en
   gardant les anciens noms de colonnes attendus par RePoE : alias de la fork et alias des colonnes
   seulement renommées (mêmes voisines, ex. Mods.IsEssenceOnlyModifier -> IsUnscalable).
2. Stats de trade lues dans un fichier local (TRADE2_STATS_FILE) : le site de trade refuse le cloud.
3. Adresse du serveur de patch forcée par AUGUR_CDN_URL (ggpk.exposed peut retarder sur un patch).
4. Marqueurs de traduction inconnus (nouveaux en 1.0) gardés en valeur brute au lieu d'arrêter.
5. Texte des mods non calculé : Augur le reconstruit depuis stat_translations (traduction_stats.py)
   et c'était l'étape la plus lente (plus de 30 min en 1.0).
6. Domaines de mods inconnus de PyPoE notés « unknown » ; type de recharge 5 accepté ; flacons sans
   BuffDefinition acceptés.

Utilisation : `python plan_b_retouches.py --travail DOSSIER [--schema schema.min.json]`.
"""

from __future__ import annotations

import argparse
import importlib.util
import re
import sys
import urllib.request
from collections import defaultdict
from pathlib import Path

SCHEMA_URL = "https://github.com/poe-tool-dev/dat-schema/releases/download/latest/schema.min.json"


def remplacer(p: Path, avant: str, apres: str, marque: str) -> None:
    s = p.read_text(encoding="utf-8")
    if marque in s:
        return
    if s.count(avant) != 1:
        raise SystemExit(f"{p} a changé : retouche « {marque} » impossible")
    p.write_text(s.replace(avant, apres), encoding="utf-8")
    print(f"retouche appliquée : {p.name} ({marque})")


def retouches_repoe(repoe: Path, pypoe: Path) -> None:
    util = repoe / "RePoE/parser/util.py"
    remplacer(
        util,
        '    url = requests.get(f"https://ggpk.exposed/version?poe={n}").text.strip()',
        '    import os  # AUGUR_CDN_URL\n'
        '    url = os.environ.get("AUGUR_CDN_URL") or requests.get(f"https://ggpk.exposed/version?poe={n}").text.strip()',
        "AUGUR_CDN_URL",
    )
    st = repoe / "RePoE/parser/poe2/stat_translations.py"
    s = st.read_text(encoding="utf-8")
    if "TRADE2_STATS_FILE" not in s:
        a = '        with urlopen(\n            Request(\n                "https://www.pathofexile.com/api/trade2/data/stats",'
        b = ('        import os as _os\n        _src = _os.environ.get("TRADE2_STATS_FILE")\n'
             '        with (open(_src, "rb") if _src else urlopen(\n            Request(\n'
             '                "https://www.pathofexile.com/api/trade2/data/stats",')
        a2 = '        ) as req:\n            data = json.load(req)'
        b2 = '        )) as req:\n            data = json.load(req)'
        if s.count(a) != 1 or s.count(a2) != 1:
            raise SystemExit("RePoE a changé : retouche des stats de trade impossible, voir stat_translations.py")
        st.write_text(s.replace(a, b).replace(a2, b2), encoding="utf-8")
        print("retouche appliquée : stat_translations.py (TRADE2_STATS_FILE)")
    mods = repoe / "RePoE/parser/poe2/mods.py"
    remplacer(
        mods,
        "            try:\n"
        "                lines = get_translation(mod, translation_cache, lang=self.language).lines\n"
        "            except Exception as e:\n"
        "                print(f\"Translation error for mod {mod['Id']}\", e)\n"
        "                lines = None\n",
        "            lines = None  # retouche Augur : texte reconstruit par Augur depuis stat_translations\n",
        "retouche Augur : texte",
    )
    remplacer(
        mods,
        '"domain": domain.name.lower(),',
        '"domain": domain.name.lower() if hasattr(domain, "name") else "unknown",  # retouche Augur',
        '"unknown",  # retouche Augur',
    )
    remplacer(
        repoe / "RePoE/parser/constants.py",
        "    EXPEND_POWER_CHARGE = 3\n    NONE = 4\n",
        "    EXPEND_POWER_CHARGE = 3\n    NONE = 4\n    UNKNOWN_5 = 5  # retouche Augur (1.0)\n",
        "UNKNOWN_5 = 5  # retouche Augur",
    )
    remplacer(
        repoe / "RePoE/parser/poe2/base_items.py",
        '    if flask_row is None or flask_row["BuffDefinitionsKey"] is None:\n        return None',
        '    try:\n        if flask_row is None or flask_row["BuffDefinitionsKey"] is None:\n            return None\n'
        "    except KeyError:  # retouche Augur : flacons 1.0 sans BuffDefinition\n        return None",
        "flacons 1.0 sans BuffDefinition",
    )
    tr = pypoe / "PyPoE/poe/file/translations.py"
    remplacer(
        tr,
        "            else:\n"
        "                raise TypeError(\n"
        '                    f"Uncaptured quantifier {partial}, add in PyPoE/poe/translations.py"\n'
        "                )",
        "            else:\n"
        "                # retouche Augur : marqueur inconnu (nouveau en 1.0) = valeur brute\n"
        "                toks = partial.split()\n"
        '                if not re.fullmatch(r"[a-z][a-z0-9_]*", toks[0]) or not all(t.isdigit() for t in toks[1:]):\n'
        "                    raise TypeError(\n"
        '                        f"Uncaptured quantifier {partial}, add in PyPoE/poe/translations.py"\n'
        "                    )\n"
        "                if toks[0] not in self.handlers:\n"
        '                    print("marqueur de traduction inconnu, valeur brute :", toks[0])\n'
        "                    TranslationQuantifier(id=toks[0])\n"
        "                self.index_handlers.setdefault(toks[0], []).extend(int(t) for t in toks[1:])",
        "marqueur inconnu (nouveau en 1.0)",
    )
    s = tr.read_text(encoding="utf-8")
    if not re.search(r"^import re$", s, re.M):
        tr.write_text(s.replace("import warnings\n", "import re\nimport warnings\n", 1), encoding="utf-8")


def regenerer_spec(pypoe: Path, schema: Path) -> None:
    """Description des tables PoE 2 depuis dat-schema, avec les anciens noms en alias."""
    from PyPoE.poe import constants
    from PyPoE.poe.file.specification.fields import VirtualField
    from PyPoE.poe.file.specification.generation import import_dat_schema as g

    dest = pypoe / "PyPoE/poe/file/specification/data/poe2.py"
    origine = dest.with_name("poe2_fork.py")
    if not origine.exists():
        origine.write_text(dest.read_text(encoding="utf-8"), encoding="utf-8")
    spec_mod = importlib.util.spec_from_file_location("poe2_fork", origine)
    m = importlib.util.module_from_spec(spec_mod)
    spec_mod.loader.exec_module(m)
    ancienne = m.specification

    tables = g._load_dat_schema_tables(g._read_dat_schema_local(str(schema)), 2)
    vf: dict = defaultdict(dict)
    for table, fields in g.virtual_fields_mappings[constants.VERSION.POE2].items():
        for f in fields:
            vf[table][f.name] = f
    colonnes = {t.name: [c.name for c in t.columns] for t in tables}
    alias = []
    for nom_table, fichier in ancienne.items():
        t = nom_table.removesuffix(".dat")
        if t not in colonnes:
            continue
        nouv = colonnes[t]
        connues = {n for n in nouv if n}
        for nom in fichier.fields:
            if nom not in vf[t] and nom not in connues:
                for cible in g.common_aliases(nom):
                    if cible not in vf[t] and cible in connues:
                        vf[t][nom] = VirtualField(nom, (cible,), alias=True)
                        break
        for nom, f in fichier.virtual_fields.items():
            if nom not in vf[t] and nom not in connues:
                vf[t][nom] = f
        anciens = list(fichier.fields)
        ext = ["^"] + nouv + ["$"]
        for i, nom in enumerate(anciens):
            if nom in connues or nom in vf[t]:
                continue
            avant = anciens[i - 1] if i else "^"
            apres = anciens[i + 1] if i + 1 < len(anciens) else "$"
            cands = [j for j in range(1, len(ext) - 1) if ext[j] and ext[j - 1] == avant and ext[j + 1] == apres]
            if len(cands) == 1:
                vf[t][nom] = VirtualField(nom, (ext[cands[0]],), alias=True)
                alias.append(f"{t}.{nom} -> {ext[cands[0]]}")
    g._write_spec(g._convert_tables(tables, vf, 2), str(dest))
    print("description des tables régénérée depuis dat-schema ; colonnes renommées :", ", ".join(alias) or "aucune")


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("--travail", type=Path, required=True)
    p.add_argument("--schema", type=Path, help="schema.min.json de dat-schema (téléchargé sinon)")
    p.add_argument("--sans-schema", action="store_true", help="garder la description des tables de la fork")
    a = p.parse_args()
    repoe, pypoe = a.travail / "repoe", a.travail / "PyPoE"
    retouches_repoe(repoe, pypoe)
    if not a.sans_schema:
        schema = a.schema or a.travail / "schema.min.json"
        if not a.schema:
            with urllib.request.urlopen(SCHEMA_URL, timeout=120) as r:
                schema.write_bytes(r.read())
        regenerer_spec(pypoe, schema)


if __name__ == "__main__":
    sys.exit(main())
