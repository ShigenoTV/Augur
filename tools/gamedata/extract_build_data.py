#!/usr/bin/env python3
"""Données embarquées par le moteur pour comparer un objet au personnage.

Entrées :

    skills.json   RePoE PoE 2 (https://repoe-fork.github.io/poe2/skills.json)
    skill_gems.json (facultatif) RePoE PoE 2 : compétences accordées par
                  chaque gemme, pour les gemmes dont le dégât est porté par un
                  second effet (munitions, pièges, totems, cris…)
    base_items.json (facultatif) RePoE PoE 2 : bases d'armes, pour les attaques
    tree.json     arbre passif de Path of Building PoE 2
                  (src/TreeData/<version>/tree.json, licence MIT)

Sortie (JSON canonique, déterministe) :

    crates/poe2-core/data/gemmes.json   chaque sort à dégâts par niveau
                                        (Lightning Bolt et Arc vérifiés en jeu,
                                        les autres en formule générique), et le
                                        texte des effets de chaque support
    crates/poe2-core/data/arbre.json    texte des stats de chaque passif

Utilisation :

    python tools/gamedata/extract_build_data.py --skills skills.json \\
        --tree tree.json --tree-version 0_4 --out crates/poe2-core/data

Python 3.11+, bibliothèque standard seulement.
"""

from __future__ import annotations

import argparse
import json
import math
import re
import sys
from pathlib import Path

# Archétypes vérifiés en jeu : obligatoires dans skills.json.
ACTIVES = {"LightningBoltPlayer": "Lightning Bolt", "ArcPlayer": "Arc"}

# Types de dégâts du jeu -> clés du moteur.
ELEMENTS = {
    "physical": "physique",
    "fire": "feu",
    "cold": "froid",
    "lightning": "foudre",
    "chaos": "chaos",
}
# Tags de compétence -> élément (bonus de niveaux « Fire Spell Skills »…).
TAGS = {"Physical": "physique", "Fire": "feu", "Cold": "froid", "Lightning": "foudre", "Chaos": "chaos"}

# « [Chain|Chains] » -> « Chains », « [Lightning] » -> « Lightning ».
BRACKET = re.compile(r"\[([^\]|]+)(?:\|([^\]]+))?\]")


class DonneesError(Exception):
    """Entrée inattendue : le format RePoE ou PoB a probablement changé."""


def clean(text: str) -> str:
    return BRACKET.sub(lambda m: m.group(2) or m.group(1), text)


def _stat_value(stat_set: dict, level: dict, stat_id: str) -> float | None:
    """Valeur d'une stat d'un niveau : les valeurs sont alignées sur `static.stats`."""
    # 1.0 : un jeu de stats sans stat fixe n'a plus de clé « stats ».
    statiques = (stat_set.get("static") or {}).get("stats") or []
    ids = [s.get("id") for s in statiques]
    if stat_id not in ids:
        return None
    i = ids.index(stat_id)
    values = level.get("stats") or []
    if i < len(values) and values[i] is not None:
        return float(values[i]["value"])
    static = statiques[i]
    return float(static["value"]) if "value" in static else None


# Stats de gemme des ailments à dégâts -> (stat du moteur, nature) ; la
# valeur est celle du niveau. Les drapeaux (sans valeur) valent la constante.
AILMENTS = {
    "base_chance_to_poison_on_hit_%": ("poison_chance", "added"),
    "chance_to_poison_on_hit_with_attacks_%": ("poison_chance", "added"),
    "poison_chance_+%": ("poison_chance", "increased"),
    "base_chance_to_inflict_bleeding_%": ("bleed_chance", "added"),
    "bleed_on_hit_with_attacks_%": ("bleed_chance", "added"),
    "base_chance_to_ignite_%": ("ignite_chance", "added"),
    "ignite_chance_+%": ("ignite_chance", "increased"),
    "active_skill_ignite_chance_+%_final": ("ignite_chance", "more"),
    "base_ignite_effect_+%": ("ignite_magnitude", "increased"),
    "active_skill_ignite_effect_+%_final": ("ignite_magnitude", "more"),
    "active_skill_bleeding_effect_+%_final": ("bleed_magnitude", "more"),
    "ignite_duration_+%": ("ignite_duration", "increased"),
    "base_bleed_duration_+%": ("bleed_duration", "increased"),
}
DRAPEAUX_AILMENTS = {
    "global_poison_on_hit": ("poison_chance", "added", 100.0),
    "attacks_inflict_bleeding_on_hit": ("bleed_chance", "added", 100.0),
    "global_bleed_on_hit": ("bleed_chance", "added", 100.0),
    "always_ignite": ("ignite_chance", "added", 100.0),
    "never_ignite": ("ignite_chance", "more", -100.0),
    "active_skill_never_freeze_shock_ignite": ("ignite_chance", "more", -100.0),
    "cannot_poison": ("poison_chance", "more", -100.0),
    "cannot_cause_bleeding": ("bleed_chance", "more", -100.0),
}


def _ailments(stat_set: dict, level: dict) -> list:
    """Effets de la gemme sur les ailments à dégâts : [stat, nature, valeur]."""
    out = []
    ids = {x.get("id") for x in (stat_set.get("static") or {}).get("stats") or []}
    for stat_id, (stat, nature) in AILMENTS.items():
        v = _stat_value(stat_set, level, stat_id)
        if v:
            out.append([stat, nature, v])
    for stat_id, (stat, nature, v) in DRAPEAUX_AILMENTS.items():
        if stat_id in ids:
            out.append([stat, nature, v])
    return out


def _degats(stat_set: dict, level: dict, prefixe: str = "spell") -> dict:
    """Dégâts de base à ce niveau, par type ({} s'il n'en a pas).

    `prefixe` : « spell » (sorts) ou « secondary » (dégâts secondaires des
    cris, auras et effets au sol : Seismic Cry, Radiance, Flamewalker…).
    """
    out = {}
    for jeu, cle in ELEMENTS.items():
        dmin = _stat_value(stat_set, level, f"{prefixe}_minimum_base_{jeu}_damage")
        dmax = _stat_value(stat_set, level, f"{prefixe}_maximum_base_{jeu}_damage")
        if dmin is not None and dmax is not None and dmax > 0:
            out[cle] = [dmin, dmax]
    return out


def _ids(stat_set: dict) -> set:
    return {x.get("id") for x in (stat_set.get("static") or {}).get("stats") or []}


# Mécaniques que la formule générique ne sait pas chiffrer : le dégât dépend
# d'un autre dégât (overkill, saignement restant…), pas de la gemme ni de l'arme.
MECANIQUES_A_PART = {
    "herald_of_ash_%_overkill_damage_as_fire_attack_damage": "dégâts tirés de l'overkill",
    "triggered_blood_moon_crystals_physical_damage_equal_to_x_permilliage_of_remaining_bleed_damage": (
        "dégâts tirés du saignement restant"
    ),
}


def _mecanique_a_part(s: dict) -> str | None:
    for st in s.get("stat_sets") or []:
        for stat_id in _ids(st):
            if stat_id in MECANIQUES_A_PART:
                return MECANIQUES_A_PART[stat_id]
    return None


def _set_de_degats(s: dict, prefixe: str = "spell") -> dict | None:
    """Premier jeu de stats qui porte des dégâts de sort à chaque niveau.

    Le premier est souvent celui de l'impact ; certains sorts (Frostflame Nova,
    Galvanic Field…) le mettent en second, derrière un effet sans dégâts.
    """
    for st in s.get("stat_sets") or []:
        levels = st.get("per_level") or {}
        if levels and all(_degats(st, lv, prefixe) for lv in levels.values()):
            return st
    return None


def _dot(stat_set: dict, level: dict) -> dict:
    """Dégâts dans le temps de base de la compétence, par seconde et par type."""
    out = {}
    for jeu, cle in ELEMENTS.items():
        v = _stat_value(stat_set, level, f"base_{jeu}_damage_to_deal_per_minute")
        if v:
            out[cle] = round(v / 60, 4)
    return out


def _set_de_dot(s: dict) -> dict | None:
    """Premier jeu de stats qui porte des dégâts dans le temps à chaque niveau."""
    for st in s.get("stat_sets") or []:
        levels = st.get("per_level") or {}
        if levels and all(_dot(st, lv) for lv in levels.values()):
            return st
    return None


def _dot_de_sort(s: dict) -> bool:
    """Les mods de dégâts des sorts s'appliquent-ils à ses dégâts dans le temps ?"""
    types = ((s.get("active_skill") or {}).get("types")) or []
    if "DegenOnlySpellDamage" in types:
        return True
    return any(
        x.get("id") == "spell_damage_modifiers_apply_to_skill_dot"
        for st in s.get("stat_sets") or []
        for x in (st.get("static") or {}).get("stats") or []
    )


def _ajouter_dot(s: dict, out: dict) -> None:
    """Ajoute aux niveaux de `out` les dégâts dans le temps de la compétence."""
    st = _set_de_dot(s)
    if st is None:
        return
    for lvl, data in st["per_level"].items():
        if lvl in out["niveaux"]:
            out["niveaux"][lvl]["dot"] = _dot(st, data)
    if _dot_de_sort(s):
        out["dot_sort"] = True


VITESSE_JEU_DE_STATS = "supplementary_stat_container_attack_speed_+%_final"


DEUX_ARMES_DEGATS = "active_skill_damage_+%_final_while_dual_wielding"
DEUX_ARMES_VITESSE = "active_skill_attack_speed_+%_final_while_dual_wielding"
# Les deux armes frappent à chaque attaque : stat du jeu repris par Path of Building PoE 2
# v0.28.0 (`doubleHitsWhenDualWielding`) ; le « more » de dégâts à deux armes n'en dit rien.
DEUX_ARMES_COUPS = ("display_skill_hits_with_both_weapons_when_dual_wielding",)


def _ajouter_deux_armes(st: dict, out: dict) -> None:
    """Règles de l'attaque à deux armes (stats du jeu de stats qui frappe) : les deux
    armes frappent à chaque attaque (« Hits with both weapons »), dégâts et vitesse
    « more » propres au maniement de deux armes. Sans ces stats, les attaques
    alternent entre les mains."""
    niveau = (st.get("per_level") or {}).get("20") or {}
    ids = _ids(st)
    regle = {}
    if any(i in ids for i in DEUX_ARMES_COUPS):
        regle["deux_coups"] = True
    for cle, stat in (("degats_more", DEUX_ARMES_DEGATS), ("vitesse_more", DEUX_ARMES_VITESSE)):
        v = _stat_value(st, niveau, stat)
        if v:
            regle[cle] = v
    if regle:
        out["deux_armes"] = regle


def _ajouter_recharge(s: dict, out: dict) -> None:
    """Temps de recharge d'une compétence lancée : il plafonne sa cadence. Avec
    plusieurs utilisations stockées, il n'est pas arrondi au tick serveur."""
    static = s.get("static") or {}
    # Recharge fixe, sinon celle du niveau 20 (Pounce, Rending Dash).
    cooldown = static.get("cooldown") or ((s.get("per_level") or {}).get("20") or {}).get("cooldown") or 0
    if not cooldown:
        return
    out["temps_recharge"] = cooldown / 1000
    stockees = int(static.get("stored_uses") or 1)
    if stockees > 1:
        out["utilisations_stockees"] = stockees


def _ajouter_munitions(skill_id: str, toutes: dict, out: dict) -> None:
    """Carreaux d'arbalète par chargement et vitesse de rechargement propre, lus
    sur la compétence de munitions de la gemme (« Load … », `<nom>AmmoPlayer`)."""
    if not skill_id.endswith("Player"):
        return
    m = toutes.get(skill_id[: -len("Player")] + "AmmoPlayer")
    if not isinstance(m, dict):
        return
    for st in m.get("stat_sets") or []:
        niveau = (st.get("per_level") or {}).get("20") or {}
        carreaux = _stat_value(st, niveau, "base_number_of_crossbow_bolts")
        if carreaux:
            out["carreaux"] = carreaux
            vitesse = _stat_value(st, niveau, "active_skill_reload_speed_+%_final")
            if vitesse:
                out["rechargement_more"] = vitesse
            return


def active(
    skills: dict, skill_id: str, name: str, verifiee: bool = True, prefixe: str = "spell"
) -> dict:
    s = skills.get(skill_id)
    if not isinstance(s, dict):
        raise DonneesError(f"compétence {skill_id} absente de skills.json")
    stat_set = s["stat_sets"][0] if verifiee else _set_de_degats(s, prefixe)
    # Sort sans coup (Contagion, Tornado…) : seulement des dégâts dans le temps.
    sans_coup = stat_set is None and not verifiee and _set_de_dot(s) is not None
    if sans_coup:
        stat_set = _set_de_dot(s)
    if stat_set is None:
        raise DonneesError(f"{skill_id} : aucun jeu de stats avec des dégâts")
    static = stat_set["static"]
    niveaux = {}
    for lvl, data in sorted(stat_set["per_level"].items(), key=lambda kv: int(kv[0])):
        degats = _degats(stat_set, data, prefixe)
        if not degats and not sans_coup:
            raise DonneesError(f"{skill_id} niveau {lvl} : dégâts absents")
        n = {"degats": degats}
        ailments = _ailments(stat_set, data)
        if ailments:
            n["ailments"] = ailments
        chains = _stat_value(stat_set, data, "number_of_chains")
        if chains is not None:
            n["chaines"] = chains
        niveaux[lvl] = n
    types = ((s.get("active_skill") or {}).get("types")) or []
    elements = sorted({TAGS[t] for t in types if t in TAGS})
    if not elements:
        elements = sorted({e for n in niveaux.values() for e in n["degats"]})
    # Sans temps d'incantation : sort déclenché (ou persistant). Sa cadence
    # dépend de ce qui le déclenche : on prend son temps de recharge, sinon
    # 1 par seconde, ce qui garde juste la comparaison d'objets en %.
    declenche = not s.get("cast_time")
    cooldown = ((s.get("static") or {}).get("cooldown")) or 0
    temps = s["cast_time"] / 1000 if not declenche else (cooldown / 1000 if cooldown else 1.0)
    out = {
        "nom": name,
        "temps_incantation": temps,
        "critique_base": static.get("crit_chance", 0) / 100,
        "niveaux": niveaux,
        "elements": elements,
        "verifiee": verifiee,
    }
    if declenche:
        out["declenche"] = True
    else:
        _ajouter_recharge(s, out)
    if prefixe == "secondary":
        out["genre"] = "secondaire"
    if not verifiee:
        _ajouter_dot(s, out)
    for q in static.get("quality_stats") or []:
        per_mille = (q.get("stats") or {}).get("number_of_chains")
        if per_mille is not None:
            out["chaines_par_qualite"] = per_mille / 1000
    ids = {x.get("id"): x for x in static["stats"]}
    if "arc_damage_+%_final_from_infusion_consumption" in ids:
        out["infusion"] = {
            "element": "foudre",
            "degats_more": ids["arc_damage_+%_final_from_infusion_consumption"]["value"],
            "chaines": ids["arc_chains_gained_from_infusion_consumption"]["value"],
        }
    return out


def _joueur(skill_id: str, s: dict, accordees: dict) -> bool:
    """Compétence du joueur : suffixe « Player », ou accordée par une gemme."""
    if s.get("is_support"):
        return False
    if skill_id in accordees:
        return True
    return skill_id.endswith("Player") and not skill_id.startswith(("GS", "GT", "Mtx", "Archnemesis"))


def _nom(skill_id: str, s: dict, accordees: dict) -> str | None:
    """Nom affiché ; celui de la gemme quand le jeu le complète (« Spectre: {0} »)."""
    name = ((s.get("active_skill") or {}).get("display_name") or "").strip()
    if name.startswith("["):
        return None
    # Effet secondaire sans nom (le tir d'une baliste, l'explosion d'une
    # illusion) : nom de la gemme.
    if not name or "{" in name or "[" in name:
        name = accordees.get(skill_id) or ""
    name = name.replace("{0}", "").strip(" :")
    if not name or "[" in name or "{" in name:
        return None
    return name


def sort_generique(skill_id: str, s: dict, accordees: dict | None = None) -> str | None:
    """Nom du sort si c'est une gemme de joueur à dégâts calculable, sinon None."""
    accordees = accordees or {}
    if not _joueur(skill_id, s, accordees):
        return None
    a = s.get("active_skill") or {}
    name = _nom(skill_id, s, accordees)
    if not name or "Spell" not in (a.get("types") or []):
        return None
    try:
        if _set_de_degats(s) is not None or _set_de_dot(s) is not None:
            return name
        return None
    except (KeyError, TypeError, ValueError):
        return None


def secondaire(skill_id: str, s: dict, accordees: dict | None = None) -> str | None:
    """Nom de la compétence si ses dégâts sont « secondaires » (ni sort ni attaque)."""
    accordees = accordees or {}
    if not _joueur(skill_id, s, accordees):
        return None
    name = _nom(skill_id, s, accordees)
    if not name:
        return None
    types = (s.get("active_skill") or {}).get("types") or []
    try:
        if _set_de_degats(s, "secondary") is not None:
            return name
        # Dégâts dans le temps seuls, hors sort (Blood Pool) : même traitement.
        if "Spell" not in types and "Attack" not in types and _set_de_dot(s) is not None:
            return name
        return None
    except (KeyError, TypeError, ValueError):
        return None


def gemmes_accordees(gems: dict | None) -> tuple[dict, list]:
    """Compétences accordées par les gemmes actives publiées.

    Renvoie {compétence: nom de la gemme} et, pour chaque gemme, son nom et la
    liste de ses compétences dans l'ordre du jeu (la première est celle que
    Path of Building enregistre dans `skillId`).
    """
    accordees, par_gemme = {}, []
    for gm in (gems or {}).values():
        if not isinstance(gm, dict) or gm.get("gem_type") not in ("active", "spirit"):
            continue
        base = gm.get("base_item") or {}
        nom = (base.get("display_name") or "").strip()
        if base.get("release_state") != "released" or not nom or nom.startswith(("[", "Playtest")):
            continue
        effets = [e for e in gm.get("grants_skills") or [] if e]
        if not effets:
            continue
        par_gemme.append((nom, effets))
        for e in effets:
            accordees.setdefault(e, nom)
    return accordees, par_gemme


def actives(skills: dict, accordees: dict | None = None) -> dict:
    """Archétypes vérifiés, puis toutes les autres compétences à dégâts (formule générique)."""
    accordees = accordees or {}
    out = {k: active(skills, k, v) for k, v in ACTIVES.items()}
    for skill_id, s in skills.items():
        if skill_id in out or not isinstance(s, dict) or _mecanique_a_part(s):
            continue
        name = sort_generique(skill_id, s, accordees)
        if name:
            out[skill_id] = active(skills, skill_id, name, verifiee=False)
            continue
        m = minion(skill_id, s, accordees)
        if m:
            out[skill_id] = m
            continue
        a = attaque(skill_id, s, accordees, skills)
        if a:
            out[skill_id] = a
            continue
        name = secondaire(skill_id, s, accordees)
        if name:
            out[skill_id] = active(skills, skill_id, name, verifiee=False, prefixe="secondary")
    for skill_id, g in out.items():
        _ajouter_types(skills[skill_id], g)
    return dict(sorted(out.items()))


def _ajouter_types(s: dict, out: dict) -> None:
    """Types de la compétence (et de ses minions) : décident des supports compatibles."""
    a = s.get("active_skill") or {}
    if a.get("types"):
        out["types"] = list(a["types"])
    if a.get("minion_types"):
        out["types_minion"] = list(a["minion_types"])


def alias(par_gemme: list, calculees: dict) -> dict:
    """Compétence enregistrée par PoB -> compétence calculée de la même gemme.

    Pour une munition d'arbalète, un piège, un totem ou un cri, PoB enregistre
    le premier effet de la gemme (« Load Explosive Shot », le lancer du piège),
    qui n'a pas de dégâts ; le tir, l'explosion ou l'onde de choc est le
    deuxième. On prend le premier effet calculé, dans l'ordre du jeu.
    """
    out = {}
    for _, effets in par_gemme:
        principal = effets[0]
        if principal in calculees:
            continue
        autre = next((e for e in effets[1:] if e in calculees), None)
        if autre:
            out[principal] = autre
    return dict(sorted(out.items()))


def sans_dps(par_gemme: list, skills: dict, calculees: dict, liens: dict) -> dict:
    """Gemmes actives sans DPS calculé, et pourquoi (message de l'overlay)."""
    out = {}
    for _, effets in par_gemme:
        principal = effets[0]
        if principal in calculees or principal in liens:
            continue
        types = ((skills.get(principal) or {}).get("active_skill") or {}).get("types") or []
        defaut = (
            "offrande : renforce les minions, pas de dégâts propres"
            if "Offering" in types
            else "pas de dégâts propres (aura, buff, marque, malédiction ou méta-gemme)"
        )
        raison = next(
            (r for e in effets if (r := _mecanique_a_part(skills.get(e) or {}))),
            defaut,
        )
        out[principal] = raison
    return dict(sorted(out.items()))


# Niveau des minions selon le niveau de la gemme (2 par niveau) et dégâts de
# base d'un monstre allié par niveau (1 à 100) : Path of Building PoE 2,
# src/Data/Misc.lua (`minionLevelTable`, `monsterAllyDamageTable`), licence MIT.
DEGATS_ALLIE = [
    3.11, 4.42, 5.82, 7.31, 8.92, 10.63, 12.46, 14.42, 16.51, 18.73,
    21.1, 23.62, 26.31, 29.16, 32.19, 35.42, 38.83, 42.46, 46.31, 50.39,
    54.71, 59.29, 64.14, 69.27, 74.69, 80.43, 86.5, 92.91, 99.69, 106.84,
    114.4, 122.37, 130.79, 139.67, 149.04, 158.91, 169.32, 180.29, 191.86, 204.04,
    216.86, 230.37, 244.6, 259.57, 275.32, 291.9, 309.34, 327.69, 346.98, 367.27,
    388.59, 411.01, 434.57, 459.32, 485.33, 512.66, 541.35, 571.49, 603.14, 636.37,
    671.26, 707.87, 746.3, 786.63, 828.94, 873.34, 919.91, 968.76, 1019.99, 1073.72,
    1130.06, 1189.13, 1251.06, 1315.98, 1384.03, 1455.34, 1530.08, 1608.4, 1690.46, 1776.43,
    1866.5, 1960.84, 2059.66, 2163.16, 2271.56, 2385.06, 2503.91, 2628.36, 2758.64, 2895.03,
    3037.8, 3187.24, 3343.66, 3507.35, 3678.66, 3857.93, 4045.51, 4241.77, 4447.11, 4661.93,
]


def minion(skill_id: str, s: dict, accordees: dict | None = None) -> dict | None:
    """Gemme de minions : dégâts relatifs d'un minion allié à son niveau.

    Les dégâts propres à chaque minion (multiplicateur, temps d'attaque) ne
    sont pas dans RePoE : le DPS est un indice, juste en % entre deux objets.
    """
    accordees = accordees or {}
    if not _joueur(skill_id, s, accordees):
        return None
    a = s.get("active_skill") or {}
    name = _nom(skill_id, s, accordees)
    types = a.get("types") or []
    if not name or "CreatesMinion" not in types:
        return None
    ids = {
        x.get("id")
        for st in s.get("stat_sets") or []
        for x in (st.get("static") or {}).get("stats") or []
    }
    mt = a.get("minion_types")
    # « base_deal_no_damage » vise la compétence du joueur (l'invocation), pas
    # ses minions : seuls ceux qui ne frappent pas (aucun type) sont écartés.
    if "base_deal_no_damage" in ids and not mt:
        return None
    mt = mt or []
    if "Attack" in mt:
        genre = "minion_attaque"
    elif "Spell" in mt:
        genre = "minion_sort"
    elif "Aura" in mt:
        genre = None
    else:
        # Type de minion non renseigné (Squire, Demon Magus…) : indice d'attaque,
        # sauf pour une offrande (un buff de minions, pas un minion qui frappe).
        genre = "minion_attaque" if not mt and "Offering" not in types else None
    levels = sorted((s.get("per_level") or {}), key=int)
    if genre is None or len(levels) < 2:
        return None
    niveaux = {}
    for lvl in levels:
        d = DEGATS_ALLIE[min(2 * int(lvl), 100) - 1]
        niveaux[lvl] = {"degats": {"physique": [d, d]}}
    return {
        "nom": name,
        "genre": genre,
        "temps_incantation": 1.0,
        "critique_base": 5.0,
        "niveaux": niveaux,
        "elements": [],
        "verifiee": False,
    }


CONVERSION = "active_skill_base_physical_damage_%_to_convert_to_"


def attaque(
    skill_id: str, s: dict, accordees: dict | None = None, toutes: dict | None = None
) -> dict | None:
    """Attaque de joueur à dégâts : efficacité par niveau, vitesse, conversion.

    Le premier jeu de stats est parfois un effet sans dégâts (le cristal de
    Frozen Locus, l'impulsion d'Elemental Sundering, le roulé de Rolling Slam) :
    on prend le premier qui frappe.
    """
    accordees = accordees or {}
    if not _joueur(skill_id, s, accordees):
        return None
    a = s.get("active_skill") or {}
    name = _nom(skill_id, s, accordees)
    types = a.get("types") or []
    if not name or "Attack" not in types:
        return None
    st = next(
        (
            x
            for x in s.get("stat_sets") or []
            if x.get("per_level") and "base_deal_no_damage" not in _ids(x)
        ),
        None,
    )
    if st is None:
        return None
    stats = (st.get("static") or {}).get("stats") or []
    ids = {x.get("id"): x for x in stats}
    niveaux = {}
    for lvl, data in sorted(st["per_level"].items(), key=lambda kv: int(kv[0])):
        niveaux[lvl] = {"degats": {}, "multiplicateur": float(data.get("damage_multiplier") or 100)}
        ailments = _ailments(st, data)
        if ailments:
            niveaux[lvl]["ailments"] = ailments
    conversion = {}
    for jeu, cle in ELEMENTS.items():
        x = ids.get(CONVERSION + jeu)
        if x and x.get("value"):
            conversion[cle] = float(x["value"])
    asm = ((s.get("static") or {}).get("attack_speed_multiplier")) or 0
    # Vitesse d'attaque propre au jeu de stats qui frappe (« more », Charged Slash +15 %).
    vit = _stat_value(st, (st.get("per_level") or {}).get("20") or {}, VITESSE_JEU_DE_STATS) or 0
    out = {
        "nom": name,
        "genre": "attaque",
        "temps_incantation": 1.0,
        "critique_base": 0.0,
        "niveaux": niveaux,
        "elements": sorted({TAGS[t] for t in types if t in TAGS}),
        "verifiee": False,
        "vitesse_attaque": round((100.0 + asm) * (1 + vit / 100), 6),
    }
    if conversion:
        out["conversion"] = {"physique": conversion}
    _ajouter_recharge(s, out)
    _ajouter_munitions(skill_id, toutes or {}, out)
    _ajouter_deux_armes(st, out)
    _ajouter_dot(s, out)
    return out


# Classes d'armes du jeu (RePoE `item_class`) -> classes affichées en jeu.
CLASSES_ARMES = {
    "Claw": "Claws",
    "Dagger": "Daggers",
    "One Hand Sword": "One Hand Swords",
    "One Hand Axe": "One Hand Axes",
    "One Hand Mace": "One Hand Maces",
    "Spear": "Spears",
    "Flail": "Flails",
    "Two Hand Sword": "Two Hand Swords",
    "Two Hand Axe": "Two Hand Axes",
    "Two Hand Mace": "Two Hand Maces",
    "Warstaff": "Quarterstaves",
    "Bow": "Bows",
    "Crossbow": "Crossbows",
    "Talisman": "Talismans",
}


# Implicites cachés des bases d'armes (RePoE `mods.json`) : part des dégâts de base
# d'un autre type (« % base damage is fire ») et dégâts de base ajoutés (arcs : chaos,
# bâtons de combat : foudre). Le jeu ne les affiche pas comme une ligne d'objet : ils
# sont dans les dégâts de la base, comme dans Path of Building.
IMPLICITE_CONVERSION = "local_weapon_implicit_hidden_%_base_damage_is_"
IMPLICITE_AJOUT = "local_weapon_implicit_hidden_added_{}_{}_damage"
TYPES_IMPLICITES = {"fire": "feu", "cold": "froid", "lightning": "foudre", "chaos": "chaos"}


def degats_base(p: dict, implicites: list[str], mods: dict | None) -> dict:
    """Dégâts de base par type (physique, puis éléments et chaos des implicites cachés)."""
    phys = [float(p.get("physical_damage_min") or 0), float(p.get("physical_damage_max") or 0)]
    conv: dict[str, float] = {}
    ajout: dict[str, list[float]] = {}
    for mod_id in implicites if mods else []:
        for st in (mods.get(mod_id) or {}).get("stats") or []:
            sid, v = st.get("id") or "", float(st.get("min") or 0)
            if sid.startswith(IMPLICITE_CONVERSION):
                t = TYPES_IMPLICITES.get(sid[len(IMPLICITE_CONVERSION) :])
                if t:
                    conv[t] = conv.get(t, 0.0) + v
            for t_en, t in TYPES_IMPLICITES.items():
                for i, borne in enumerate(("minimum", "maximum")):
                    if sid == IMPLICITE_AJOUT.format(borne, t_en):
                        ajout.setdefault(t, [0.0, 0.0])[i] += v
    total = min(sum(conv.values()), 100.0)
    out = {}
    reste = [float(math.floor(x * (100.0 - total) / 100.0)) for x in phys]
    if reste[1] > 0:
        out["physique"] = reste
    for t in TYPES_IMPLICITES.values():
        d = [float(math.floor(x * conv.get(t, 0.0) / 100.0)) for x in phys]
        a = ajout.get(t, [0.0, 0.0])
        d = [d[0] + a[0], d[1] + a[1]]
        if d[1] > 0:
            out[t] = d
    return out


def rechargements_pob(chemin: Path | None) -> dict:
    """Temps de rechargement des arbalètes par base (`ReloadTimeBase` de Path of
    Building, Data/Bases/crossbow.lua) : la table WeaponTypes du jeu n'est pas
    dans RePoE."""
    if chemin is None or not chemin.exists():
        return {}
    texte = chemin.read_text(encoding="utf-8")
    out = {}
    for bloc in texte.split("itemBases[")[1:]:
        nom = re.search(r'name = "([^"]+)"', bloc)
        r = re.search(r"ReloadTimeBase = ([0-9.]+)", bloc)
        if nom and r:
            out[nom.group(1)] = float(r.group(1))
    return out


def temps_attaque_pob(chemins: list[Path] | None) -> dict:
    """Temps ajouté au temps d'attaque de l'arme par compétence, en secondes
    (`additionalAttackTime` de Path of Building, Data/Skills/*.lua) : la colonne
    `AdditionalAttackTime` du jeu n'est pas dans RePoE. Constant par niveau."""
    out = {}
    for chemin in chemins or []:
        if not chemin.exists():
            continue
        texte = chemin.read_text(encoding="utf-8")
        for bloc in re.split(r'^skills\["', texte, flags=re.M)[1:]:
            v = re.search(r"additionalAttackTime = ([0-9.]+)", bloc)
            if v:
                out[bloc.split('"', 1)[0]] = float(v.group(1))
    return out


def temps_coup_pob(chemins: list[Path] | None) -> dict:
    """Canalisations à relâchement : temps entre deux coups en multiple du temps
    d'utilisation (`hitTimeMultiplier = channelPercentOfAttackTime` de Path of Building
    PoE 2 v0.27.0, valeur de `channel_end_duration_as_%_of_use_time` ; Snipe 133 %)."""
    out = {}
    for chemin in chemins or []:
        if not chemin.exists():
            continue
        texte = chemin.read_text(encoding="utf-8")
        for bloc in re.split(r'^skills\["', texte, flags=re.M)[1:]:
            if "hitTimeMultiplier = activeSkill.skillData.channelPercentOfAttackTime" not in bloc:
                continue
            v = re.search(r'"channel_end_duration_as_%_of_use_time", ([0-9.]+)', bloc)
            if v:
                out[bloc.split('"', 1)[0]] = float(v.group(1)) / 100
    return out


# Stats de PoB PoE 2 qui fixent l'intervalle entre deux coups (`hitTimeOverride`, v0.28.0).
INTERVALLE_COUPS_POB = (
    "twister_hit_interval_ms",
    "solar_orb_base_pulse_frequency_ms",
    "lightning_storm_hit_frequency_ms",
    "blade_pillar_beam_frequency_ms",
    "archon_of_chayula_tornado_attack_interval_ms",
    "active_skill_damage_tick_interval_ms",
    "world_cutter_sand_hit_frequency_ms",
    "voltaic_barrier_damage_interval_ms",
    "batwing_brume_batstorm_hit_interval_ms",
    "sand_disk_hit_frequency_ms",
)


def intervalle_coups_pob(chemins: list[Path] | None) -> dict:
    """Compétences qui frappent à intervalle fixe, en secondes (`hitTimeOverride` de Path of
    Building PoE 2 v0.28.0) : seulement quand la stat est dans le premier jeu de stats, celui
    que calcule Augur (Geyser 0,15 s, Voltaic Barrier 0,25 s)."""
    out = {}
    for chemin in chemins or []:
        if not chemin.exists():
            continue
        texte = chemin.read_text(encoding="utf-8")
        for bloc in re.split(r'^skills\["', texte, flags=re.M)[1:]:
            premier = bloc.split("statSets", 1)[-1].split("\n\t\t[2] = {", 1)[0]
            for stat in INTERVALLE_COUPS_POB:
                v = re.search(r'\{ "%s", ([0-9.]+)' % re.escape(stat), premier)
                if v and float(v.group(1)) > 0:
                    out[bloc.split('"', 1)[0]] = float(v.group(1)) / 1000
                    break
    return out


def recharge_sans_limite_pob(chemins: list[Path] | None) -> set[str]:
    """Compétences dont le temps de recharge ne limite pas la cadence (`flag("CooldownDoesNotLimitSkillSpeed")`
    de Path of Building, Data/Skills/*.lua ; 1.0 : Flame Breath du Wyvern, canalisé)."""
    out = set()
    for chemin in chemins or []:
        if not chemin.exists():
            continue
        texte = chemin.read_text(encoding="utf-8")
        for bloc in re.split(r'^skills\["', texte, flags=re.M)[1:]:
            if 'flag("CooldownDoesNotLimitSkillSpeed")' in bloc:
                out.add(bloc.split('"', 1)[0])
    return out


def armes(bases: dict, mods: dict | None = None, rechargements: dict | None = None) -> dict:
    """Bases d'armes : dégâts de base par type, temps d'attaque, critique."""
    out = {}
    for b in bases.values():
        classe = CLASSES_ARMES.get(b.get("item_class"))
        p = b.get("properties") or {}
        name = (b.get("name") or "").strip()
        if not classe or not name or not p.get("attack_time"):
            continue
        degats = degats_base(p, b.get("implicits") or [], mods)
        out[name] = {
            "classe": classe,
            "physique": degats.pop("physique", [0.0, 0.0]),
            "temps_attaque": p["attack_time"] / 1000,
            "critique": (p.get("critical_strike_chance") or 0) / 100,
        }
        if degats:
            out[name]["elements"] = degats
        if (rechargements or {}).get(name):
            out[name]["rechargement"] = rechargements[name]
    return dict(sorted(out.items()))


def supports(skills: dict) -> dict:
    """Texte des effets de chaque support (statique, sinon niveau 1)."""
    out = {}
    for skill_id, s in skills.items():
        if not isinstance(s, dict) or not s.get("is_support"):
            continue
        sets = s.get("stat_sets") or []
        if not sets:
            continue
        texts = dict((sets[0].get("static") or {}).get("stat_text") or {})
        first = (sets[0].get("per_level") or {}).get("1") or {}
        texts.update(first.get("stat_text") or {})
        lines = sorted({clean(t) for t in texts.values() if t})
        if lines:
            out[skill_id] = lines
    return dict(sorted(out.items()))


def compatibilite(skills: dict) -> dict:
    """Types requis, exclus et ajoutés de chaque support, en notation polonaise
    inverse comme dans le jeu (« Spell, Hit, AND »)."""
    out = {}
    for skill_id, s in skills.items():
        g = s.get("support_gem") if isinstance(s, dict) and s.get("is_support") else None
        if not g:
            continue
        c = {
            cle: list(g[champ])
            for cle, champ in (
                ("requis", "allowed_types"),
                ("exclus", "excluded_types"),
                ("ajoutes", "added_types"),
            )
            if g.get(champ)
        }
        if g.get("supports_gems_only"):
            c["gemmes_seulement"] = True
        # Temps de recharge imposé aux compétences supportées (Hourglass, Burst
        # Nova…). Les méta-gemmes de déclenchement portent le leur, pas celui-là.
        cd = (s.get("static") or {}).get("cooldown")
        if cd and not skill_id.startswith("SupportMeta"):
            c["recharge"] = cd / 1000
            if ((s.get("static") or {}).get("stored_uses") or 1) > 1:
                c["recharge_non_arrondie"] = True
        if c:
            out[skill_id] = c
    return dict(sorted(out.items()))


def tree(data: dict) -> dict:
    nodes = data.get("nodes")
    if not isinstance(nodes, dict):
        raise DonneesError("tree.json : « nodes » absent")
    out = {}
    for node_id, n in nodes.items():
        if not isinstance(n, dict):
            continue
        stats = n.get("stats")
        if stats:
            out[node_id] = [clean(s) for s in stats]
        # Passif à choix multiple (tatouages et récompenses de quête, sur l'arbre
        # depuis PoB PoE 2 v0.27.0) : une entrée « nœud:effet » par option, l'option
        # choisie étant notée dans le build (<VariantOverride>).
        for option in n.get("options") or []:
            if isinstance(option, dict) and option.get("effectId") is not None and option.get("stats"):
                out[f"{node_id}:{option['effectId']}"] = [clean(s) for s in option["stats"]]
    return dict(sorted(out.items(), key=lambda kv: tuple(int(x) for x in kv[0].split(":"))))


def write(path: Path, obj) -> None:
    path.write_text(
        json.dumps(obj, ensure_ascii=False, sort_keys=True, separators=(",", ":")) + "\n",
        encoding="utf-8",
    )


def main(argv: list[str] | None = None) -> int:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("--skills", type=Path, required=True)
    p.add_argument("--bases", type=Path, help="base_items.json de RePoE (armes)")
    p.add_argument("--mods", type=Path, help="mods.json de RePoE (implicites cachés des armes)")
    p.add_argument(
        "--pob-arbaletes", type=Path, help="Data/Bases/crossbow.lua de PoB PoE 2 (rechargement)"
    )
    p.add_argument(
        "--pob-competences", type=Path, nargs="*",
        help="Data/Skills/*.lua de PoB PoE 2 (temps d'attaque ajouté par compétence)",
    )
    p.add_argument("--gems", type=Path, help="skill_gems.json de RePoE (effets de chaque gemme)")
    p.add_argument("--tree", type=Path, required=True)
    p.add_argument("--tree-version", required=True)
    p.add_argument("--repoe-version", help="version RePoE de skills.json, notée dans gemmes.json")
    p.add_argument("--out", type=Path, required=True)
    a = p.parse_args(argv)
    try:
        skills = json.loads(a.skills.read_text(encoding="utf-8"))
        tree_data = json.loads(a.tree.read_text(encoding="utf-8-sig"))
        gems = json.loads(a.gems.read_text(encoding="utf-8")) if a.gems else None
        accordees, par_gemme = gemmes_accordees(gems)
        calculees = actives(skills, accordees)
        for sid, t in temps_attaque_pob(a.pob_competences).items():
            if sid in calculees and calculees[sid].get("genre") == "attaque":
                calculees[sid]["temps_attaque_additionnel"] = t
        for sid, t in temps_coup_pob(a.pob_competences).items():
            if sid in calculees:
                calculees[sid]["temps_coup"] = t
        for sid, t in intervalle_coups_pob(a.pob_competences).items():
            if sid in calculees:
                calculees[sid]["intervalle_coups"] = t
        for sid in recharge_sans_limite_pob(a.pob_competences):
            if sid in calculees:
                calculees[sid].pop("temps_recharge", None)
        gemmes = {
            "actives": calculees,
            "supports": supports(skills),
            "compatibilite": compatibilite(skills),
        }
        if gems is not None:
            liens = alias(par_gemme, calculees)
            gemmes["alias"] = liens
            gemmes["sans_dps"] = sans_dps(par_gemme, skills, calculees, liens)
        if a.bases:
            mods = json.loads(a.mods.read_text(encoding="utf-8")) if a.mods else None
            gemmes["armes"] = armes(
                json.loads(a.bases.read_text(encoding="utf-8")),
                mods,
                rechargements_pob(a.pob_arbaletes),
            )
        if a.repoe_version:
            gemmes["repoe_version"] = a.repoe_version
        arbre = {"version": a.tree_version, "passifs": tree(tree_data)}
    except (DonneesError, KeyError, TypeError, ValueError) as e:
        print(f"erreur : {e}", file=sys.stderr)
        return 1
    a.out.mkdir(parents=True, exist_ok=True)
    write(a.out / "gemmes.json", gemmes)
    write(a.out / "arbre.json", arbre)
    print(
        f"{len(gemmes['actives'])} compétences ({len(gemmes.get('alias', {}))} par un second effet), "
        f"{len(gemmes.get('armes', {}))} armes, "
        f"{len(gemmes['supports'])} supports, "
        f"{len(arbre['passifs'])} passifs "
        f"(arbre {a.tree_version})"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
