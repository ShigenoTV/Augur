"""Compare les sorties de PoB PoE 2 (pob.json) et du moteur d'Augur
(augur.jsonl) cas par cas : coup moyen, chance de critique, cadence, DPS.

Usage : python analyse.py SIM [--donnees FICHIER] [--verifier FICHIER]
  --donnees  écrit la liste des compétences qui concordent avec PoB
             (crates/poe2-core/data/simulation.json) ;
  --verifier échoue si une compétence de cette liste ne concorde plus.
Écrit SIM/rapport.json (compte par cas et statut, écarts détaillés).
"""

import argparse
import collections
import json
import sys
from pathlib import Path

MESURES = [("coup_moyen", "brut"), ("chance_critique", "CritChance"),
           ("incantations_par_seconde", "Speed"), ("dps", "TotalDPS")]


def proche(a, b, tol):
    return a is not None and b is not None and abs(a - b) <= tol * max(abs(b), 1e-9)


def statut(p, a):
    if not a or "valeurs" not in a:
        return "erreur_augur"
    if a.get("minion_relatif"):
        return "minion"
    if not p.get("TotalDPS"):
        return "pob_sans_dps"
    v = a["valeurs"]
    for tol, nom in ((0.01, "ok"), (0.03, "ok3")):
        if all(proche(v.get(x), p.get(y), tol) for x, y in MESURES):
            return nom
    return "ecart"


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("sim", type=Path)
    ap.add_argument("--donnees", type=Path)
    ap.add_argument("--verifier", type=Path)
    a = ap.parse_args()
    pob = json.loads((a.sim / "pob.json").read_text(encoding="utf-8"))
    aug = {}
    for ligne in (a.sim / "augur.jsonl").read_text(encoding="utf-8").splitlines():
        r = json.loads(ligne)
        aug[Path(r["fichier"]).name] = r
    comptes = collections.Counter()
    par_gemme = collections.defaultdict(dict)
    ecarts = []
    for p in pob:
        if "fichier" not in p:
            comptes[(p["cas"], "erreur_pob")] += 1
            continue
        r = aug.get(Path(p["fichier"]).name)
        s = statut(p, r)
        comptes[(p["cas"], s)] += 1
        if p["cas"] != "support":
            par_gemme[p["cible"]][p["cas"]] = s
        if s == "ecart":
            v = r["valeurs"]
            ecarts.append({
                "cas": p["cas"], "gemme": p["name"], "support": p.get("support"),
                **{f"{x}/{y}": round(v[x] / p[y], 3) if p.get(y) else None for x, y in MESURES},
            })
    bon = {"ok", "ok3"}
    concordantes = sorted(
        g for g, c in par_gemme.items()
        if c.get("base") in bon and c.get("objets", "ok") in bon and c.get("double", "ok") in bon
    )
    rapport = {
        "comptes": {f"{c}:{s}": n for (c, s), n in sorted(comptes.items())},
        "concordantes": len(concordantes),
        "ecarts": ecarts,
    }
    (a.sim / "rapport.json").write_text(json.dumps(rapport, indent=1, ensure_ascii=False),
                                         encoding="utf-8")
    for k, n in rapport["comptes"].items():
        print(f"{k:28} {n}")
    print(f"compétences concordantes : {len(concordantes)}")
    if a.donnees:
        a.donnees.write_text(json.dumps({"concordantes": concordantes}, indent=1) + "\n",
                             encoding="utf-8")
    if a.verifier:
        attendues = json.loads(a.verifier.read_text(encoding="utf-8"))["concordantes"]
        perdues = sorted(set(attendues) - set(concordantes))
        if perdues:
            print(f"ne concordent plus avec PoB : {', '.join(perdues)}", file=sys.stderr)
            return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
