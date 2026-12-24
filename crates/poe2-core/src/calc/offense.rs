//! Calcul offensif : DPS d'un sort contre une cible.
//!
//! Ordre des opérations (fiche « ordre des opérations des dégâts », confiance
//! `supposé` tant que le Theorycrafter ne l'a pas validée) :
//!
//! 1. dégâts de base de la gemme + dégâts ajoutés × efficacité des dégâts ajoutés ;
//! 2. × (1 + Σ increased / 100) sur `damage`, `spell_damage`,
//!    `elemental_damage` (types élémentaires) et `<type>_damage` ;
//! 3. × Π (1 + more / 100) sur les mêmes stats ;
//! 4. mitigation de la cible : résistance moins pénétration (la pénétration ne
//!    fait pas descendre une résistance positive sous 0), armure pour le physique ;
//! 5. coup moyen × (1 + chance de critique × bonus de dégâts critiques) ;
//! 6. × incantations par seconde, arrondies à 2 décimales comme le panneau
//!    d'information du jeu (I-16, mesuré : 77 510,26 × 1,55 = 120 140,9).
//!
//! C'est le seul arrondi interne : les autres relèvent de l'affichage et de
//! la tolérance des cas golden.

use std::collections::BTreeMap;

use super::defense::reduction_armure;
use super::moddb::ModDb;
use super::modifier::TypeModificateur;
use super::stats::{self, TypeDegats};
use super::trace::{Contribution, Trace, nombre};
use super::{Cible, Competence, GenreCompetence};

/// Bonus de dégâts critiques de base de PoE 2, en pourcentage.
pub const BONUS_CRITIQUE_BASE: f64 = 100.0;

pub struct Offense {
    /// Moyenne par type avant mitigation de la cible.
    pub par_type_brut: Vec<(TypeDegats, f64)>,
    pub multiplicateur_critique: f64,
    pub dps: Trace,
    pub coup_moyen: Trace,
    pub coup_moyen_brut: Trace,
    pub chance_critique: Trace,
    pub bonus_critique: Trace,
    pub incantations_par_seconde: Trace,
    /// DPS des dégâts dans le temps de la compétence, s'il y en a (déjà
    /// compris dans `dps`).
    pub dps_dot: Option<Trace>,
}

fn stats_degats(t: TypeDegats, genre: GenreCompetence) -> Vec<String> {
    let propre = match genre {
        GenreCompetence::Sort => Some(stats::SPELL_DAMAGE),
        GenreCompetence::Attaque => Some(stats::ATTACK_DAMAGE),
        // Dégâts secondaires : ni sort ni attaque, seuls les mods généraux comptent.
        GenreCompetence::Secondaire => None,
        // Les mods du personnage ne touchent pas ses minions.
        GenreCompetence::MinionAttaque | GenreCompetence::MinionSort => {
            return vec![stats::MINION_DAMAGE.to_string()];
        }
    };
    let mut v = vec![stats::DAMAGE.to_string(), stats::HIT_DAMAGE.to_string()];
    v.extend(propre.map(str::to_string));
    if t.est_elementaire() {
        v.push(stats::ELEMENTAL_DAMAGE.to_string());
    }
    v.push(t.stat_degats());
    v
}

fn refs(v: &[String]) -> Vec<&str> {
    v.iter().map(String::as_str).collect()
}

/// Dégâts d'un type avant conversion : gemme + ajoutés × efficacité.
fn degats_avant_conversion(
    db: &ModDb,
    comp: &Competence,
    t: TypeDegats,
) -> Option<([f64; 2], Trace)> {
    let [gmin, gmax] = comp.degats.get(&t).copied().unwrap_or([0.0, 0.0]);
    let (smin, smax) = match comp.genre {
        GenreCompetence::Sort => (t.stat_ajoutes_min(), t.stat_ajoutes_max()),
        GenreCompetence::Attaque => (t.stat_ajoutes_attaque_min(), t.stat_ajoutes_attaque_max()),
        // Aucun dégât ajouté du personnage pour ses minions, ni pour des
        // dégâts secondaires.
        GenreCompetence::MinionAttaque
        | GenreCompetence::MinionSort
        | GenreCompetence::Secondaire => (String::new(), String::new()),
    };
    let amin = db.somme(TypeModificateur::Added, &[smin.as_str()]);
    let amax = db.somme(TypeModificateur::Added, &[smax.as_str()]);
    if gmin == 0.0 && gmax == 0.0 && amin.valeur == 0.0 && amax.valeur == 0.0 {
        return None;
    }
    let eff = comp.efficacite_degats_ajoutes / 100.0;
    let bmin = gmin + amin.valeur * eff;
    let bmax = gmax + amax.valeur * eff;

    let mut t_ajoutes = Trace::feuille(
        "dégâts ajoutés (moyenne, après efficacité)",
        (amin.valeur + amax.valeur) / 2.0 * eff,
    )
    .avec_formule(format!(
        "({} à {}) × {}%",
        nombre(amin.valeur),
        nombre(amax.valeur),
        nombre(comp.efficacite_degats_ajoutes)
    ));
    t_ajoutes.contributions = amin.contributions;
    t_ajoutes.contributions.extend(amax.contributions);
    let t_gemme = Trace::feuille("dégâts de la gemme (moyenne)", (gmin + gmax) / 2.0)
        .avec_formule(format!("{} à {}", nombre(gmin), nombre(gmax)));
    let trace = Trace::feuille(
        format!("dégâts {} avant conversion (moyenne)", t.nom()),
        (bmin + bmax) / 2.0,
    )
    .avec_formule(format!("{} à {}", nombre(bmin), nombre(bmax)))
    .avec_enfants([t_gemme, t_ajoutes]);
    Some(([bmin, bmax], trace))
}

/// Pourcentages de conversion par type source, puis par type cible.
pub type Repartition = BTreeMap<TypeDegats, BTreeMap<TypeDegats, f64>>;
/// Gains : (source, cible, pourcentage).
pub type Gains = Vec<(SourceGain, TypeDegats, f64)>;

/// Source d'un gain « gain X% of Y as extra Z ».
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceGain {
    /// « of Damage » : le total de tous les types.
    Tous,
    Type(TypeDegats),
}

/// Une étape de conversion (compétence ou équipement), fiche 01 :
/// 1. les gains se calculent sur les montants d'avant l'étape et s'ajoutent ;
/// 2. les conversions s'appliquent aux montants obtenus, gains compris,
///    ramenées à 100 % par type source si elles dépassent, sans enchaînement
///    dans l'étape.
///
/// Les opérations sont linéaires : minimum et maximum sont traités à part.
pub fn etape_conversion(
    montants: &BTreeMap<TypeDegats, [f64; 2]>,
    conversions: &Repartition,
    gains: &[(SourceGain, TypeDegats, f64)],
) -> BTreeMap<TypeDegats, [f64; 2]> {
    let mut total = [0.0; 2];
    for v in montants.values() {
        total[0] += v[0];
        total[1] += v[1];
    }
    let mut apres_gains = montants.clone();
    for (source, cible, pct) in gains {
        let depart = match source {
            SourceGain::Tous => total,
            SourceGain::Type(t) => montants.get(t).copied().unwrap_or([0.0; 2]),
        };
        let e = apres_gains.entry(*cible).or_insert([0.0; 2]);
        e[0] += depart[0] * pct / 100.0;
        e[1] += depart[1] * pct / 100.0;
    }
    let mut sortie = apres_gains.clone();
    for (source, cibles) in conversions {
        let somme: f64 = cibles
            .iter()
            .filter(|(c, _)| *c != source)
            .map(|(_, p)| p.max(0.0))
            .sum();
        if somme <= 0.0 {
            continue;
        }
        let echelle = if somme > 100.0 { 100.0 / somme } else { 1.0 };
        let depart = apres_gains.get(source).copied().unwrap_or([0.0; 2]);
        for (cible, pct) in cibles {
            if cible == source || *pct <= 0.0 {
                continue;
            }
            let part = pct * echelle / 100.0;
            for (i, d) in depart.iter().enumerate() {
                let transfert = d * part;
                sortie.entry(*source).or_insert([0.0; 2])[i] -= transfert;
                sortie.entry(*cible).or_insert([0.0; 2])[i] += transfert;
            }
        }
    }
    sortie
}

/// Conversions et gains de l'étape 2, lus dans les modificateurs.
fn etape_equipement(db: &ModDb) -> (Repartition, Gains, Vec<Contribution>) {
    let mut conv = BTreeMap::new();
    let mut gains = Vec::new();
    let mut contributions = Vec::new();
    for cible in TypeDegats::TOUS {
        let stat = stats::stat_gain_tous(cible);
        let g = db.somme(TypeModificateur::Added, &[stat.as_str()]);
        if g.valeur != 0.0 {
            gains.push((SourceGain::Tous, cible, g.valeur));
            contributions.extend(g.contributions);
        }
        for source in TypeDegats::TOUS {
            if source == cible {
                continue;
            }
            let stat = stats::stat_gain(source, cible);
            let g = db.somme(TypeModificateur::Added, &[stat.as_str()]);
            if g.valeur != 0.0 {
                gains.push((SourceGain::Type(source), cible, g.valeur));
                contributions.extend(g.contributions);
            }
            let stat = stats::stat_conversion(source, cible);
            let c = db.somme(TypeModificateur::Added, &[stat.as_str()]);
            if c.valeur != 0.0 {
                conv.entry(source)
                    .or_insert_with(BTreeMap::new)
                    .insert(cible, c.valeur);
                contributions.extend(c.contributions);
            }
        }
    }
    (conv, gains, contributions)
}

fn gains_competence(comp: &Competence) -> Gains {
    let mut v = Vec::new();
    for (source, cibles) in &comp.gain {
        let source = match source.as_str() {
            "degats" => SourceGain::Tous,
            autre => match TypeDegats::TOUS.into_iter().find(|t| t.nom() == autre) {
                Some(t) => SourceGain::Type(t),
                // Refusé par `valider` ; ignoré ici par prudence.
                None => continue,
            },
        };
        for (cible, pct) in cibles {
            v.push((source, *cible, *pct));
        }
    }
    v
}

fn trace_repartition(libelle: &str, m: &BTreeMap<TypeDegats, [f64; 2]>) -> Trace {
    let total: f64 = m.values().map(|v| (v[0] + v[1]) / 2.0).sum();
    Trace::feuille(libelle, total).avec_enfants(m.iter().map(|(t, v)| {
        Trace::feuille(t.nom(), (v[0] + v[1]) / 2.0).avec_formule(format!(
            "{} à {}",
            nombre(v[0]),
            nombre(v[1])
        ))
    }))
}

/// Applique increased et more du type final aux dégâts d'un type.
fn degats_type(
    db: &ModDb,
    genre: GenreCompetence,
    t: TypeDegats,
    [bmin, bmax]: [f64; 2],
    origine: Vec<Trace>,
) -> (f64, f64, Trace) {
    let s = stats_degats(t, genre);
    let s = refs(&s);
    let t_inc = db.trace_increased("increased", &s);
    let t_more = db.trace_more("more", &s);
    let mult = t_inc.valeur * t_more.valeur;
    let min = bmin * mult;
    let max = bmax * mult;
    let trace = Trace::feuille(format!("dégâts {} (moyenne)", t.nom()), (min + max) / 2.0)
        .avec_formule(format!(
            "({} à {}) × {} × {} = {} à {}",
            nombre(bmin),
            nombre(bmax),
            nombre(t_inc.valeur),
            nombre(t_more.valeur),
            nombre(min),
            nombre(max)
        ))
        .avec_enfants(origine)
        .avec_enfants([t_inc, t_more]);
    (min, max, trace)
}

/// Résistance effective d'une cible : la pénétration ne fait pas descendre
/// une résistance positive sous 0 et ne réduit pas une résistance négative.
pub fn resistance_effective_cible(res: f64, penetration: f64) -> f64 {
    if res > 0.0 {
        (res - penetration).max(0.0)
    } else {
        res
    }
}

/// Multiplicateur de dégâts subis par la cible pour un type donné.
fn mitigation_cible(db: &ModDb, cible: &Cible, t: TypeDegats, moyenne: f64) -> Trace {
    if t == TypeDegats::Physique {
        let dr = reduction_armure(cible.armure, moyenne);
        return Trace::feuille("multiplicateur de dégâts subis (armure)", 1.0 - dr).avec_formule(
            format!(
                "1 − réduction {}% (armure {} contre un coup de {})",
                nombre(dr * 100.0),
                nombre(cible.armure),
                nombre(moyenne)
            ),
        );
    }
    let res = cible.resistances.get(&t).copied().unwrap_or(0.0);
    let sp = t.stat_penetration();
    let pen = db.somme(TypeModificateur::Added, &[sp.as_str()]);
    let effective = resistance_effective_cible(res, pen.valeur);
    let mut t_pen = Trace::feuille("pénétration", pen.valeur);
    t_pen.contributions = pen.contributions;
    Trace::feuille(
        "multiplicateur de dégâts subis (résistance)",
        1.0 - effective / 100.0,
    )
    .avec_formule(format!(
        "1 − résistance effective {}% (résistance {}%, pénétration {}%, plancher 0 si positive)",
        nombre(effective),
        nombre(res),
        nombre(pen.valeur)
    ))
    .avec_enfant(t_pen)
}

/// Durée d'un tick serveur, en secondes (recharges arrondies au tick supérieur).
pub const TICK_SERVEUR: f64 = 0.033;

/// Cadence utilisée par le DPS du panneau : arrondie à 2 décimales (I-16).
/// Le petit décalage absorbe les erreurs de représentation (1 / 0,8 s).
pub fn arrondi_cadence(cadence: f64) -> f64 {
    (cadence * 100.0 + 1e-9).round() / 100.0
}

pub fn calculer(db: &ModDb, comp: &Competence, cible: &Cible) -> Offense {
    // 1 à 4 : coup moyen par type, avant et après mitigation.
    let mut brut = 0.0;
    let mut net = 0.0;
    let mut enfants_brut = Vec::new();
    let mut enfants_net = Vec::new();
    let mut par_type_brut = Vec::new();

    // 1-2 : gemme et ajoutés ; 3 : conversions et gains en deux étapes.
    let mut avant = BTreeMap::new();
    let mut traces_avant = BTreeMap::new();
    for t in TypeDegats::TOUS {
        if let Some((v, tr)) = degats_avant_conversion(db, comp, t) {
            avant.insert(t, v);
            traces_avant.insert(t, tr);
        }
    }
    let (conv2, gains2, contrib2) = if comp.genre.est_minion() {
        Default::default()
    } else {
        etape_equipement(db)
    };
    let gains1 = gains_competence(comp);
    let sans_conversion =
        comp.conversion.is_empty() && gains1.is_empty() && conv2.is_empty() && gains2.is_empty();
    let apres = if sans_conversion {
        avant.clone()
    } else {
        let e1 = etape_conversion(&avant, &comp.conversion, &gains1);
        etape_conversion(&e1, &conv2, &gains2)
    };
    let t_conversion = (!sans_conversion).then(|| {
        let e1 = etape_conversion(&avant, &comp.conversion, &gains1);
        let mut t2 = trace_repartition("après l'étape 2 (équipement, arbre, buffs)", &apres);
        t2.contributions = contrib2;
        Trace::feuille(
            "conversions et gains",
            apres.values().map(|v| (v[0] + v[1]) / 2.0).sum(),
        )
        .avec_formule("gains sur les montants d'avant l'étape, puis conversions, étape par étape")
        .avec_enfants([
            trace_repartition("avant conversion", &avant),
            trace_repartition("après l'étape 1 (compétence)", &e1),
            t2,
        ])
    });

    for t in TypeDegats::TOUS {
        let Some(base) = apres.get(&t).copied() else {
            continue;
        };
        let mut origine: Vec<Trace> = traces_avant.remove(&t).into_iter().collect();
        if let Some(tc) = &t_conversion {
            origine.push(tc.clone());
        }
        let (min, max, trace_type) = degats_type(db, comp.genre, t, base, origine);
        let moyenne = (min + max) / 2.0;
        let mitig = mitigation_cible(db, cible, t, moyenne);
        let apres = moyenne * mitig.valeur;
        brut += moyenne;
        par_type_brut.push((t, moyenne));
        net += apres;
        enfants_brut.push(trace_type.clone());
        enfants_net.push(
            Trace::feuille(format!("dégâts {} sur la cible", t.nom()), apres)
                .avec_formule(format!("{} × {}", nombre(moyenne), nombre(mitig.valeur)))
                .avec_enfants([trace_type, mitig]),
        );
    }
    let coup_moyen_brut = Trace::feuille("coup moyen avant mitigation", brut)
        .avec_formule("Σ des moyennes par type")
        .avec_enfants(enfants_brut);
    let coup_moyen = Trace::feuille("coup moyen sur la cible", net)
        .avec_formule("Σ des moyennes par type après mitigation, hors critique")
        .avec_enfants(enfants_net);

    // 5 : critique.
    let (stats_chance, stats_bonus, base_crit): (&[&str], &[&str], _) = match comp.genre {
        GenreCompetence::Sort => (
            &[stats::CRITICAL_HIT_CHANCE, stats::SPELL_CRITICAL_HIT_CHANCE],
            &[
                stats::CRITICAL_DAMAGE_BONUS,
                stats::SPELL_CRITICAL_DAMAGE_BONUS,
            ],
            "critique de base de la gemme",
        ),
        GenreCompetence::Attaque => (
            &[stats::CRITICAL_HIT_CHANCE],
            &[stats::CRITICAL_DAMAGE_BONUS],
            "critique de base de l'arme",
        ),
        GenreCompetence::Secondaire => (
            &[stats::CRITICAL_HIT_CHANCE],
            &[stats::CRITICAL_DAMAGE_BONUS],
            "critique de base de la compétence",
        ),
        GenreCompetence::MinionAttaque | GenreCompetence::MinionSort => (
            &[stats::MINION_CRITICAL_HIT_CHANCE],
            &[stats::MINION_CRITICAL_DAMAGE_BONUS],
            "critique de base des minions (supposé)",
        ),
    };
    let chance = db.evaluer(
        "chance de critique (brute)",
        stats_chance,
        Some((comp.critique_base, base_crit)),
    );
    let chance_plafonnee = chance.valeur.clamp(0.0, 100.0);
    let chance_critique = Trace::feuille("chance de critique", chance_plafonnee)
        .avec_formule(format!("min(100, {})", nombre(chance.valeur)))
        .avec_enfant(chance);
    let bonus_critique = db.evaluer(
        "bonus de dégâts critiques",
        stats_bonus,
        Some((BONUS_CRITIQUE_BASE, "bonus critique de base")),
    );
    let mult_crit = 1.0 + chance_plafonnee / 100.0 * bonus_critique.valeur / 100.0;
    let t_crit = Trace::feuille("multiplicateur moyen des critiques", mult_crit)
        .avec_formule(format!(
            "1 + {}% × {}%",
            nombre(chance_plafonnee),
            nombre(bonus_critique.valeur)
        ))
        .avec_enfants([chance_critique.clone(), bonus_critique.clone()]);

    // 6 : cadence.
    let base_cadence = if comp.temps_incantation > 0.0 {
        1.0 / comp.temps_incantation
    } else {
        0.0
    };
    let s = [match comp.genre {
        GenreCompetence::Sort | GenreCompetence::Secondaire => stats::CAST_SPEED,
        GenreCompetence::Attaque => stats::ATTACK_SPEED,
        GenreCompetence::MinionAttaque => stats::MINION_ATTACK_SPEED,
        GenreCompetence::MinionSort => stats::MINION_CAST_SPEED,
    }];
    let s: &[&str] = if comp.cadence_fixe { &[] } else { &s };
    let t_inc = db.trace_increased("increased", s);
    let t_more = db.trace_more("more", s);
    let mut cadence_libre = base_cadence * t_inc.valeur * t_more.valeur;
    // Arbalète : chaque chargement de N carreaux est suivi d'un rechargement,
    // accéléré par les mêmes mods de vitesse d'attaque.
    let mut texte_munitions = None;
    if let Some(m) = comp
        .munitions
        .filter(|m| m.carreaux > 0.0 && cadence_libre > 0.0)
    {
        let mult = t_inc.valeur * t_more.valeur * (1.0 + m.rechargement_more / 100.0);
        let rechargement = m.rechargement / mult.max(1e-9);
        let tir = cadence_libre;
        cadence_libre = m.carreaux / (m.carreaux / tir + rechargement);
        texte_munitions = Some(format!(
            "{} carreaux / ({} / {} + {} s de rechargement)",
            nombre(m.carreaux),
            nombre(m.carreaux),
            nombre(tir),
            nombre(rechargement)
        ));
    }
    let recharge = comp
        .temps_recharge
        .filter(|r| *r > 0.0 && !comp.cadence_fixe)
        .map(|r| {
            if comp.recharge_non_arrondie {
                r
            } else {
                (r / TICK_SERVEUR - 1e-9).ceil() * TICK_SERVEUR
            }
        });
    let cadence = match recharge {
        Some(r) => cadence_libre.min(1.0 / r),
        None => cadence_libre,
    };
    let mut formule = format!(
        "1 / {} s × {} × {}",
        nombre(comp.temps_incantation),
        nombre(t_inc.valeur),
        nombre(t_more.valeur)
    );
    if let Some(t) = texte_munitions {
        formule = format!("{formule} → {t}");
    }
    if let Some(r) = recharge {
        formule = format!("min({formule} ; 1 / {} s de recharge)", nombre(r));
    }
    let incantations_par_seconde = Trace::feuille("incantations par seconde", cadence)
        .avec_formule(formule)
        .avec_enfants([t_inc, t_more]);

    let cadence_affichee = arrondi_cadence(cadence);
    let t_cadence_affichee = Trace::feuille("incantations par seconde (panneau)", cadence_affichee)
        .avec_formule(format!("arrondi à 2 décimales de {}", nombre(cadence)))
        .avec_enfant(incantations_par_seconde.clone());
    let temps_coup = if comp.temps_coup > 0.0 {
        comp.temps_coup
    } else {
        1.0
    };
    let intervalle = comp.intervalle_coups.filter(|i| *i > 0.0);
    let coups_par_seconde = match intervalle {
        Some(i) => 1.0 / i,
        None => cadence_affichee / temps_coup,
    };
    let dps_coups = net * mult_crit * coups_par_seconde * comp.coups_par_attaque.max(0.0);
    let dps_dot = dps_dot(db, comp, cible);
    let mut dps = Trace::feuille(
        format!("DPS de {}", comp.nom),
        dps_coups + dps_dot.as_ref().map_or(0.0, |t| t.valeur),
    )
    .avec_formule({
        let coups = if let Some(i) = intervalle {
            format!(
                "{} × {} × 1 / {} s (coups à intervalle fixe)",
                nombre(net),
                nombre(mult_crit),
                nombre(i)
            )
        } else if temps_coup == 1.0 {
            format!(
                "{} × {} × {}",
                nombre(net),
                nombre(mult_crit),
                nombre(cadence_affichee)
            )
        } else {
            format!(
                "{} × {} × {} / {} (temps de canalisation)",
                nombre(net),
                nombre(mult_crit),
                nombre(cadence_affichee),
                nombre(temps_coup)
            )
        };
        match &dps_dot {
            None => coups,
            Some(d) => format!("{coups} + {} (dégâts dans le temps)", nombre(d.valeur)),
        }
    })
    .avec_enfants([coup_moyen.clone(), t_crit, t_cadence_affichee]);
    if let Some(d) = &dps_dot {
        dps = dps.avec_enfant(d.clone());
    }

    Offense {
        par_type_brut,
        multiplicateur_critique: mult_crit,
        dps,
        coup_moyen,
        coup_moyen_brut,
        chance_critique,
        bonus_critique,
        incantations_par_seconde,
        dps_dot,
    }
}

/// Dégâts dans le temps de la compétence, par seconde, sur la cible (fiche
/// « dégâts dans le temps », supposé) : base × increased × more des stats
/// `damage`, `damage_over_time`, du type (et `spell_damage` si la compétence
/// le permet), × (1 − résistance). Ni critique, ni pénétration, ni armure ;
/// un seul effet actif à la fois.
fn dps_dot(db: &ModDb, comp: &Competence, cible: &Cible) -> Option<Trace> {
    if comp.dot.is_empty() {
        return None;
    }
    let mut total = 0.0;
    let mut enfants = Vec::new();
    for (t, base) in &comp.dot {
        let mut s = vec![
            stats::DAMAGE.to_string(),
            stats::DAMAGE_OVER_TIME.to_string(),
            t.stat_degats(),
            t.stat_degats_dot(),
        ];
        if t.est_elementaire() {
            s.push(stats::ELEMENTAL_DAMAGE.to_string());
        }
        if comp.dot_sort {
            s.push(stats::SPELL_DAMAGE.to_string());
        }
        let s = refs(&s);
        let t_inc = db.trace_increased("increased", &s);
        let t_more = db.trace_more("more", &s);
        let res = if *t == TypeDegats::Physique {
            0.0
        } else {
            cible.resistances.get(t).copied().unwrap_or(0.0)
        };
        let v = base * t_inc.valeur * t_more.valeur * (1.0 - res / 100.0);
        total += v;
        enfants.push(
            Trace::feuille(format!("dégâts {} dans le temps par seconde", t.nom()), v)
                .avec_formule(format!(
                    "{} × {} × {} × (1 − {}%)",
                    nombre(*base),
                    nombre(t_inc.valeur),
                    nombre(t_more.valeur),
                    nombre(res)
                ))
                .avec_enfants([t_inc, t_more]),
        );
    }
    Some(
        Trace::feuille("DPS des dégâts dans le temps", total)
            .avec_formule("Σ par type, un seul effet actif à la fois (supposé)")
            .avec_enfants(enfants),
    )
}
