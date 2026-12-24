"""Plan du banc de simulation : toutes les gemmes calculées par Augur, seules,
avec trois objets, en deux armes et avec chaque support.

Usage : python plan.py SIM GEMMES_JSON
(SIM contient gems.json, supports.json et bases.json écrits par inventaire.lua.)
"""

import json
import sys
from pathlib import Path

# Objets de test : textes du jeu (majuscules comprises, comme les affiche le jeu).
OBJETS = [
    "Rarity: Rare\nSim Amulet\nGold Amulet\n+2 to Level of all Spell Skills\n"
    "40% increased Spell Damage\n30% increased Critical Hit Chance\n"
    "+20% to Critical Damage Bonus\n15% increased Cast Speed",
    "Rarity: Rare\nSim Ring\nGold Ring\nAdds 5 to 50 Lightning Damage to Attacks\n"
    "25% increased Elemental Damage\n+15% to Fire Resistance\nAdds 10 to 18 Cold Damage to Attacks",
    "Rarity: Rare\nSim Gloves\nStocky Mitts\nAdds 10 to 20 Physical Damage to Attacks\n"
    "12% increased Attack Speed\n+60 to maximum Life",
]
PREFERENCE = [
    "Two Hand Mace", "Bow", "Crossbow", "Spear", "Quarterstaff", "Staff", "Two Hand Sword", "Two Hand Axe",
    "One Hand Mace", "One Hand Sword", "Dagger", "Claw", "Flail", "One Hand Axe", "Talisman",
]
UNE_MAIN = {
    "One Hand Mace": "Fortified Hammer", "One Hand Sword": "Molten Shortsword",
    "Dagger": "Crescent Dagger", "Claw": "Talon Claw", "One Hand Axe": "Dread Hatchet",
    "Flail": "Abyssal Flail", "Spear": "Grand Spear",
}
REFERENCES = [
    ("Fireball", "FireballPlayer", None),
    ("Lightning Arrow", "LightningArrowPlayer", "Fanatic Bow"),
    ("Boneshatter", "BoneshatterPlayer", "Ruination Maul"),
]


def main() -> int:
    sim, gemmes_json = Path(sys.argv[1]), Path(sys.argv[2])
    lire = lambda n: json.loads((sim / n).read_text(encoding="utf-8"))
    bases, gems, supp = lire("bases.json"), lire("gems.json"), lire("supports.json")
    aug = json.loads(gemmes_json.read_text(encoding="utf-8"))
    armes, actives, alias, sans = aug["armes"], aug["actives"], aug["alias"], aug["sans_dps"]
    # Arme de chaque type : la base de plus haut niveau (≤ 80) connue d'Augur.
    choix = {}
    for t in {v["type"] for v in bases.values()}:
        c = [((v.get("req") or 0), n) for n, v in bases.items()
             if v["type"] == t and n in armes and (v.get("req") or 0) <= 80]
        if c:
            choix[t] = max(c)[1]
    plan = []
    for g in sorted(gems, key=lambda x: (x["name"], x["skillId"])):
        sid = g["skillId"]
        cible = alias.get(sid, sid)
        if sid in sans or cible not in actives:
            continue
        attaque = "Attack" in g["types"]
        arme = None
        if attaque:
            pref = [w for w in PREFERENCE if w in g["weaponTypes"]]
            arme = choix.get(pref[0]) if pref else None
            arme = arme or choix["Two Hand Mace"]
        plan.append({
            "gemmes": f"skillId:{sid} {g['name']} 20/0  1", "name": g["name"], "skillId": sid,
            "cible": cible, "arme": arme, "attaque": attaque, "weaponTypes": g["weaponTypes"],
        })
    cas = [dict(p, cas="base") for p in plan]
    cas += [dict(p, cas="objets", objets=OBJETS) for p in plan]
    for p in plan:
        w = [t for t in UNE_MAIN if t in p["weaponTypes"]]
        if p["attaque"] and w:
            a = UNE_MAIN[w[0]]
            cas.append(dict(p, cas="double", arme=None,
                            objets=[f"Rarity: Normal\n{a}\n{a}", f"Rarity: Normal\n{a}\n{a}"]))
    for s in sorted(supp, key=lambda x: x["name"]):
        for n, sid, arme in REFERENCES:
            cas.append({
                "cas": "support", "support": s["name"], "supportId": s["skillId"], "name": n,
                "skillId": sid, "cible": sid, "arme": arme, "attaque": arme is not None,
                "gemmes": f"skillId:{sid} {n} 20/0  1\nskillId:{s['skillId']} {s['name']} 20/0  1",
            })
    for c in cas:
        c.pop("weaponTypes", None)
    (sim / "plan.json").write_text(json.dumps(cas, indent=0), encoding="utf-8")
    print(f"{len(cas)} cas pour {len(plan)} gemmes", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())
