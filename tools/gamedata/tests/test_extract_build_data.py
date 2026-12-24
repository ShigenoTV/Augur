"""Tests de l'extraction des données de comparaison (pytest, sans réseau)."""

from __future__ import annotations

import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))

import extract_build_data as eb

SKILLS = {
    "LightningBoltPlayer": {
        "cast_time": 850,
        "is_support": False,
        "stat_sets": [
            {
                "static": {
                    "crit_chance": 1000,
                    "stats": [
                        {"id": "spell_minimum_base_lightning_damage", "type": "float"},
                        {"id": "spell_maximum_base_lightning_damage", "type": "float"},
                    ],
                },
                "per_level": {
                    "20": {"stats": [{"value": 30}, {"value": 565}]},
                    "2": {"stats": [{"value": 2}, {"value": 9}]},
                },
            }
        ],
    },
    "ArcPlayer": {
        "cast_time": 1100,
        "is_support": False,
        "stat_sets": [
            {
                "static": {
                    "crit_chance": 900,
                    "quality_stats": [{"stats": {"number_of_chains": 100}}],
                    "stats": [
                        {"id": "spell_minimum_base_lightning_damage", "type": "float"},
                        {"id": "spell_maximum_base_lightning_damage", "type": "float"},
                        {"id": "arc_damage_+%_final_from_infusion_consumption", "value": 200},
                        {"id": "arc_chains_gained_from_infusion_consumption", "value": 6},
                        {"id": "number_of_chains", "type": "additional"},
                    ],
                },
                "per_level": {
                    "20": {"stats": [{"value": 20}, {"value": 386}, None, None, {"value": 9}]}
                },
            }
        ],
    },
    "FireballPlayer": {
        "cast_time": 1000,
        "is_support": False,
        "active_skill": {"display_name": "Fireball", "types": ["Spell", "Projectile", "Fire"]},
        "stat_sets": [
            {
                "static": {
                    "crit_chance": 900,
                    "stats": [
                        {"id": "spell_minimum_base_fire_damage", "type": "float"},
                        {"id": "spell_maximum_base_fire_damage", "type": "float"},
                    ],
                },
                "per_level": {"1": {"stats": [{"value": 4}, {"value": 7}]}},
            }
        ],
    },
    # Déclenché : pas de temps d'incantation, cadence = temps de recharge.
    "TriggeredStaticShocksPlayer": {
        "cast_time": 0,
        "static": {"cooldown": 400},
        "active_skill": {"display_name": "Static Shocks", "types": ["Spell", "Lightning", "Triggered"]},
        "stat_sets": [
            {
                "static": {
                    "stats": [
                        {"id": "spell_minimum_base_lightning_damage", "type": "float"},
                        {"id": "spell_maximum_base_lightning_damage", "type": "float"},
                    ],
                },
                "per_level": {"1": {"stats": [{"value": 2}, {"value": 9}]}},
            }
        ],
    },
    # Sort sans coup : seulement des dégâts dans le temps (par minute).
    "ContagionPlayer": {
        "cast_time": 1000,
        "active_skill": {
            "display_name": "Contagion",
            "types": ["Spell", "Chaos", "DegenOnlySpellDamage"],
        },
        "stat_sets": [
            {
                "static": {
                    "stats": [
                        {"id": "base_chaos_damage_to_deal_per_minute", "type": "float"}
                    ]
                },
                "per_level": {"1": {"stats": [{"value": 600}]}},
            }
        ],
    },
    # Gemme de minions : dégâts d'un allié de niveau 2 × niveau de la gemme.
    "RaiseZombiePlayer": {
        "cast_time": 600,
        "per_level": {"1": {}, "20": {}},
        "active_skill": {
            "display_name": "Raise Zombie",
            "types": ["Minion", "CreatesMinion"],
            "minion_types": ["Attack", "Melee"],
        },
        "stat_sets": [{"static": {"stats": []}, "per_level": {"1": {}}}],
    },
    # Écartés : sans dégâts de base, sort sans dégâts, interne.
    "IncinerateChannelPlayer": {
        "cast_time": 0,
        "active_skill": {"display_name": "Burn", "types": ["Spell", "Fire"]},
        "stat_sets": [],
    },
    "BlinkPlayer": {
        "cast_time": 500,
        "active_skill": {"display_name": "Blink", "types": ["Spell"]},
        "stat_sets": [{"static": {"stats": []}, "per_level": {"1": {"stats": []}}}],
    },
    "GSShrineFirePlayer": {
        "cast_time": 500,
        "active_skill": {"display_name": "", "types": ["Spell"]},
        "stat_sets": [],
    },
    "LightningArrowPlayer": {
        "cast_time": 1000,
        "is_support": False,
        "static": {"attack_speed_multiplier": -10},
        "active_skill": {"display_name": "Lightning Arrow", "types": ["Attack", "Projectile", "Lightning"]},
        "stat_sets": [
            {
                "static": {
                    "stats": [
                        {
                            "id": "active_skill_base_physical_damage_%_to_convert_to_lightning",
                            "type": "constant",
                            "value": 80,
                        }
                    ]
                },
                "per_level": {"1": {}, "20": {"damage_multiplier": 250}},
            }
        ],
    },
    "SupportZenithPlayerTwo": {
        "is_support": True,
        "stat_sets": [
            {
                "static": {
                    "stat_text": {
                        "x": "Supported [Spell|Spells] deal 30% more Damage while you are above 90% of your Maximum Mana"
                    }
                },
                "per_level": {},
            }
        ],
    },
}

TREE = {
    "nodes": {
        "10": {"name": "Start"},
        "200": {"stats": ["12% increased [Lightning] Damage"]},
        "30": {"stats": ["3% increased Cast Speed"]},
    }
}


def test_extraction(tmp_path: Path) -> None:
    skills = tmp_path / "skills.json"
    tree = tmp_path / "tree.json"
    skills.write_text(json.dumps(SKILLS), encoding="utf-8")
    tree.write_text(json.dumps(TREE), encoding="utf-8")
    out = tmp_path / "out"
    args = ["--skills", str(skills), "--tree", str(tree), "--tree-version", "0_5", "--out", str(out)]
    assert eb.main(args) == 0
    g = json.loads((out / "gemmes.json").read_text(encoding="utf-8"))
    lb = g["actives"]["LightningBoltPlayer"]
    assert lb["temps_incantation"] == 0.85 and lb["critique_base"] == 10
    assert lb["niveaux"]["20"] == {"degats": {"foudre": [30.0, 565.0]}}
    assert lb["verifiee"] is True
    arc = g["actives"]["ArcPlayer"]
    assert arc["niveaux"]["20"] == {"degats": {"foudre": [20.0, 386.0]}, "chaines": 9.0}
    assert arc["chaines_par_qualite"] == 0.1
    assert arc["infusion"] == {"element": "foudre", "degats_more": 200, "chaines": 6}
    assert sorted(g["actives"]) == [
        "ArcPlayer",
        "ContagionPlayer",
        "FireballPlayer",
        "LightningArrowPlayer",
        "LightningBoltPlayer",
        "RaiseZombiePlayer",
        "TriggeredStaticShocksPlayer",
    ]
    co = g["actives"]["ContagionPlayer"]
    assert co["niveaux"]["1"] == {"degats": {}, "dot": {"chaos": 10.0}}
    assert co["dot_sort"] is True
    rz = g["actives"]["RaiseZombiePlayer"]
    assert rz["genre"] == "minion_attaque"
    assert rz["niveaux"]["1"] == {"degats": {"physique": [4.42, 4.42]}}
    assert rz["niveaux"]["20"] == {"degats": {"physique": [204.04, 204.04]}}
    ss = g["actives"]["TriggeredStaticShocksPlayer"]
    assert ss["declenche"] is True and ss["temps_incantation"] == 0.4
    assert "declenche" not in g["actives"]["FireballPlayer"]
    la = g["actives"]["LightningArrowPlayer"]
    assert la["genre"] == "attaque" and la["vitesse_attaque"] == 90
    assert la["niveaux"]["1"]["multiplicateur"] == 100 and la["niveaux"]["20"]["multiplicateur"] == 250
    assert la["conversion"] == {"physique": {"foudre": 80.0}}
    fb = g["actives"]["FireballPlayer"]
    assert fb["verifiee"] is False and fb["elements"] == ["feu"]
    assert fb["niveaux"]["1"] == {"degats": {"feu": [4.0, 7.0]}}
    assert g["supports"]["SupportZenithPlayerTwo"] == [
        "Supported Spells deal 30% more Damage while you are above 90% of your Maximum Mana"
    ]
    a = json.loads((out / "arbre.json").read_text(encoding="utf-8"))
    assert a["version"] == "0_5"
    assert sorted(a["passifs"]) == ["200", "30"]  # nœuds sans stats écartés
    assert a["passifs"]["200"] == ["12% increased Lightning Damage"]
    # Sortie déterministe.
    first = (out / "gemmes.json").read_bytes()
    assert eb.main(args) == 0
    assert (out / "gemmes.json").read_bytes() == first


def test_armes() -> None:
    bases = {
        "Metadata/Items/Weapons/TwoHandWeapons/Bows/FourBow6": {
            "name": "Gemini Bow",
            "item_class": "Bow",
            "properties": {
                "attack_time": 870,
                "critical_strike_chance": 500,
                "physical_damage_min": 39,
                "physical_damage_max": 72,
            },
        },
        "Metadata/Items/Rings/Ring1": {"name": "Iron Ring", "item_class": "Ring", "properties": {}},
    }
    assert eb.armes(bases) == {
        "Gemini Bow": {"classe": "Bows", "physique": [39.0, 72.0], "temps_attaque": 0.87, "critique": 5.0}
    }


def test_competence_absente(tmp_path: Path) -> None:
    skills = tmp_path / "skills.json"
    tree = tmp_path / "tree.json"
    skills.write_text("{}", encoding="utf-8")
    tree.write_text(json.dumps(TREE), encoding="utf-8")
    args = ["--skills", str(skills), "--tree", str(tree), "--tree-version", "0_5", "--out", str(tmp_path)]
    assert eb.main(args) == 1


def test_ailments_de_la_gemme() -> None:
    st = {
        "static": {
            "stats": [
                {"id": "base_chance_to_poison_on_hit_%", "type": "float"},
                {"id": "active_skill_ignite_chance_+%_final", "value": 200},
                {"id": "never_ignite", "type": "flag"},
                {"id": "base_chance_to_inflict_bleeding_%", "value": 0},
            ]
        },
    }
    lvl = {"stats": [{"value": 30}, None, None, None]}
    assert eb._ailments(st, lvl) == [
        ["poison_chance", "added", 30.0],
        ["ignite_chance", "more", 200.0],
        ["ignite_chance", "more", -100.0],
    ]
    assert eb._ailments({"static": {"stats": []}}, {}) == []


def _set(stats: list[str], per_level: dict, label: str = "x") -> dict:
    return {"id": label, "static": {"stats": [{"id": s} for s in stats]}, "per_level": per_level}


def test_second_effet_secondaire_et_mecaniques_a_part() -> None:
    """Toutes les gemmes à dégâts : second effet, premier bloc sans dégâts, dégâts secondaires."""
    attaque = {"types": ["Attack", "Hit"]}
    skills = {
        # Munition d'arbalète : le chargement n'a pas de dégâts, le tir oui.
        "ShotAmmoPlayer": {
            "active_skill": {"display_name": "Load Shot", "types": ["CrossbowAmmoSkill", "Attack"]},
            "stat_sets": [_set(["base_deal_no_damage"], {"1": {}})],
        },
        "ShotPlayer": {
            "active_skill": {"display_name": "", **attaque},
            "stat_sets": [_set([], {"1": {"damage_multiplier": 120}})],
        },
        # Premier bloc sans dégâts (le cristal), le second frappe.
        "LocusPlayer": {
            "active_skill": {"display_name": "Locus", **attaque},
            "stat_sets": [
                _set(["base_deal_no_damage"], {"1": {}}),
                _set([], {"1": {"damage_multiplier": 150}}),
            ],
        },
        # Dégâts secondaires (cri).
        "CryPlayer": {
            "active_skill": {"display_name": "Cry", "types": ["Area"]},
            "cast_time": 800,
            "stat_sets": [
                {
                    "static": {
                        "stats": [
                            {"id": "secondary_minimum_base_physical_damage"},
                            {"id": "secondary_maximum_base_physical_damage"},
                        ]
                    },
                    "per_level": {"1": {"stats": [{"value": 10}, {"value": 20}]}},
                }
            ],
        },
        # Overkill : pas de formule générique.
        "HeraldPlayer": {
            "active_skill": {"display_name": "Herald", **attaque},
            "stat_sets": [
                _set(["base_deal_no_damage"], {"1": {}}),
                _set(["herald_of_ash_%_overkill_damage_as_fire_attack_damage"], {"1": {}}),
            ],
        },
        "AuraPlayer": {
            "active_skill": {"display_name": "Aura", "types": ["Buff", "Aura"]},
            "stat_sets": [_set(["base_deal_no_damage"], {"1": {}})],
        },
    }
    gems = {
        f"Metadata/Items/Gems/{k}": {
            "gem_type": t,
            "base_item": {"display_name": n, "release_state": "released"},
            "grants_skills": e,
        }
        for k, t, n, e in [
            ("Shot", "active", "Shot", ["ShotAmmoPlayer", "ShotPlayer"]),
            ("Locus", "active", "Locus", ["LocusPlayer"]),
            ("Cry", "active", "Cry", ["CryPlayer"]),
            ("Herald", "spirit", "Herald", ["HeraldPlayer"]),
            ("Aura", "spirit", "Aura", ["AuraPlayer"]),
            ("Test", "active", "Playtest Attack", ["ShotPlayer"]),
        ]
    }
    accordees, par_gemme = eb.gemmes_accordees(gems)
    calculees = eb.actives({**SKILLS, **skills}, accordees)
    assert calculees["ShotPlayer"]["nom"] == "Shot"  # nom de la gemme, l'effet n'en a pas
    assert calculees["ShotPlayer"]["niveaux"]["1"]["multiplicateur"] == 120
    assert calculees["LocusPlayer"]["niveaux"]["1"]["multiplicateur"] == 150
    cry = calculees["CryPlayer"]
    assert cry["genre"] == "secondaire" and cry["niveaux"]["1"]["degats"] == {"physique": [10.0, 20.0]}
    assert "HeraldPlayer" not in calculees and "AuraPlayer" not in calculees
    liens = eb.alias(par_gemme, calculees)
    assert liens == {"ShotAmmoPlayer": "ShotPlayer"}
    raisons = eb.sans_dps(par_gemme, skills, calculees, liens)
    assert raisons["HeraldPlayer"] == "dégâts tirés de l'overkill"
    assert raisons["AuraPlayer"].startswith("pas de dégâts propres")
    assert set(raisons) == {"HeraldPlayer", "AuraPlayer"}


def test_compatibilite_des_supports() -> None:
    skills = {
        "SupportHourglassPlayer": {
            "is_support": True,
            "static": {"cooldown": 10000, "stored_uses": 1},
            "support_gem": {"allowed_types": ["Spell", "Attack", "OR"], "added_types": ["Cooldown"],
                            "excluded_types": None, "supports_gems_only": False},
        },
        "SupportMetaCastOnMeleeKillPlayer": {
            "is_support": True,
            "static": {"cooldown": 200},
            "support_gem": {"allowed_types": ["Melee"]},
        },
        "SupportAmalgamPlayer": {
            "is_support": True,
            "static": {"cooldown": 6000, "stored_uses": 3},
            "support_gem": {"allowed_types": ["Projectile"]},
        },
        "FireballPlayer": {"active_skill": {"types": ["Spell"]}},
    }
    c = eb.compatibilite(skills)
    assert c["SupportHourglassPlayer"] == {
        "requis": ["Spell", "Attack", "OR"], "ajoutes": ["Cooldown"], "recharge": 10.0,
    }
    # Méta-gemme : sa recharge est celle du déclenchement, pas de la compétence.
    assert "recharge" not in c["SupportMetaCastOnMeleeKillPlayer"]
    assert c["SupportAmalgamPlayer"]["recharge_non_arrondie"] is True
    assert "FireballPlayer" not in c


def test_temps_attaque_pob(tmp_path):
    lua = tmp_path / "act_str.lua"
    lua.write_text(
        'skills["BoneshatterPlayer"] = {\n\tlevels = {\n'
        "\t\t[1] = { additionalAttackTime = 0.45, baseMultiplier = 1, },\n"
        "\t\t[2] = { additionalAttackTime = 0.45, baseMultiplier = 1.1, },\n\t},\n}\n"
        'skills["CleavePlayer"] = {\n\tlevels = {\n\t\t[1] = { baseMultiplier = 1, },\n\t},\n}\n',
        encoding="utf-8",
    )
    assert eb.temps_attaque_pob([lua, tmp_path / "absent.lua"]) == {
        "BoneshatterPlayer": 0.45
    }
    assert eb.temps_attaque_pob(None) == {}


def test_recharge_sans_limite_pob(tmp_path):
    lua = tmp_path / "act_str.lua"
    lua.write_text(
        'skills["WyvernFlameBreathPlayer"] = {\n\t\t\tbaseMods = {\n'
        '\t\t\t\tflag("CooldownDoesNotLimitSkillSpeed"),\n\t\t\t},\n}\n'
        'skills["CleavePlayer"] = {\n\tlevels = {\n\t\t[1] = { baseMultiplier = 1, },\n\t},\n}\n',
        encoding="utf-8",
    )
    assert eb.recharge_sans_limite_pob([lua, tmp_path / "absent.lua"]) == {"WyvernFlameBreathPlayer"}
    assert eb.recharge_sans_limite_pob(None) == set()


def test_arbre_options_des_passifs_a_choix_multiple():
    """Tatouages de quête (PoB PoE 2 v0.27.0) : une entrée « nœud:effet » par option."""
    arbre = eb.tree(
        {
            "nodes": {
                "7855": {
                    "isMultipleChoiceVariant": True,
                    "stats": [],
                    "options": [
                        {"effectId": 47471, "stats": ["+5% to Fire Resistance"]},
                        {"effectId": 28411, "stats": ["+5 to Strength"]},
                    ],
                },
                "100": {"stats": ["+10 to Spirit"]},
            }
        }
    )
    assert list(arbre) == ["100", "7855:28411", "7855:47471"]
    assert arbre["7855:47471"] == ["+5% to Fire Resistance"]
    assert "7855" not in arbre


def test_intervalle_coups_pob(tmp_path):
    """Coups à intervalle fixe (PoB PoE 2 v0.28.0) : seulement dans le premier jeu de stats."""
    lua = tmp_path / "act_int.lua"
    lua.write_text(
        'skills["GeyserPlayer"] = {\n\tstatSets = {\n\t\t[1] = {\n'
        '\t\t\tconstantStats = {\n\t\t\t\t{ "solar_orb_base_pulse_frequency_ms", 150 },\n\t\t\t},\n'
        '\t\t},\n\t},\n}\n'
        'skills["CyclonePlayer"] = {\n\tstatSets = {\n\t\t[1] = {\n\t\t},\n\t\t[2] = {\n'
        '\t\t\tconstantStats = {\n\t\t\t\t{ "sand_disk_hit_frequency_ms", 150 },\n\t\t\t},\n'
        '\t\t},\n\t},\n}\n',
        encoding="utf-8",
    )
    assert eb.intervalle_coups_pob([lua]) == {"GeyserPlayer": 0.15}
