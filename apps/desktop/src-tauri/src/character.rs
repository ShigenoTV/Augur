//! Personnage du joueur, importé d'un code Path of Building PoE 2.
//!
//! Le code collé est gardé tel quel dans `personnage.json` (dossier de
//! données d'Augur) et relu au démarrage : c'est la seule chose persistée.
//! Il ne contient aucune donnée de compte.

use std::path::PathBuf;
use std::sync::Mutex;

use poe2_core::comparaison::competence_comparee;
use poe2_core::pob::{self, BuildPob};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::contracts::{CharacterSource, CharacterSummary};
use crate::game::Game;
use crate::time::rfc3339_now;

/// Événement émis à chaque import ou suppression (charge : `Option<CharacterInfo>`).
pub const EVENT_CHANGED: &str = "augur://character-changed";
/// Même chose pour le personnage cible (build visé).
pub const EVENT_TARGET_CHANGED: &str = "augur://target-changed";

/// Personnage actuel (celui que l'overlay compare) ou cible (build visé,
/// pour l'écart « où j'en suis, où je vais »).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Actuel,
    Cible,
}

impl Role {
    fn event(self) -> &'static str {
        match self {
            Role::Actuel => EVENT_CHANGED,
            Role::Cible => EVENT_TARGET_CHANGED,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Role::Actuel => "Personnage",
            Role::Cible => "Personnage cible",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Fichier {
    code: String,
    imported_at: String,
    /// Compétence choisie dans Augur pour le DPS (PoE 2), sinon automatique.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    competence: Option<ChoixCompetence>,
}

/// Compétence choisie par le joueur : identifiant (pour la retrouver après un
/// nouvel import) et position dans le build.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChoixCompetence {
    skill_id: String,
    groupe: usize,
    gemme: usize,
}

/// Applique le choix au build : même position si la gemme y est encore, sinon
/// la première compétence de même identifiant. `None` : compétence disparue.
fn appliquer_choix(build: &mut BuildPob, choix: &ChoixCompetence) -> Option<ChoixCompetence> {
    let competences = build.competences();
    let trouvee = competences
        .iter()
        .find(|(g, k, gemme)| {
            *g == choix.groupe && *k == choix.gemme && gemme.skill_id == choix.skill_id
        })
        .or_else(|| {
            competences
                .iter()
                .find(|(_, _, gemme)| gemme.skill_id == choix.skill_id)
        })
        .map(|(g, k, gemme)| ChoixCompetence {
            skill_id: gemme.skill_id.clone(),
            groupe: *g,
            gemme: *k,
        })?;
    build
        .imposer_competence(trouvee.groupe, trouvee.gemme)
        .then_some(trouvee)
}

/// Gemme résumée pour l'interface.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GemInfo {
    pub name: String,
    pub level: u32,
    pub quality: u32,
}

/// Ce que l'interface montre du personnage importé.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CharacterInfo {
    pub summary: CharacterSummary,
    pub imported_at: String,
    /// Compétence comparée par l'overlay.
    pub skill: Option<GemInfo>,
    pub supports: Vec<String>,
    /// La compétence comparée est un archétype vérifié (Lightning Bolt, Arc).
    pub skill_supported: bool,
    /// Emplacements équipés (noms PoB : « Weapon 1 », « Body Armour »…).
    pub equipped_slots: Vec<String>,
    pub passives: usize,
    pub tree_version: Option<String>,
    /// Compétences du build que le joueur peut choisir pour le DPS (PoE 2).
    pub skills: Vec<SkillChoice>,
    /// La compétence comparée a été choisie par le joueur (sinon automatique).
    pub skill_chosen: bool,
}

/// Une compétence du build, proposée dans la liste « DPS calculé sur ».
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillChoice {
    /// Groupe de compétences (0 = premier du set actif).
    pub group: usize,
    /// Rang parmi les gemmes actives du groupe.
    pub index: usize,
    pub name: String,
    pub level: u32,
    /// C'est la compétence comparée actuellement.
    pub selected: bool,
}

struct Charge {
    build: BuildPob,
    info: CharacterInfo,
    /// XML du code PoB, pour Path of Building embarqué.
    xml: Option<String>,
    /// Compétence choisie par le joueur (PoE 2, personnage actuel).
    choix: Option<ChoixCompetence>,
}

/// XML du code PoB, pour Path of Building embarqué (PoE 1 et PoE 2).
fn xml_pour(_game: Game, code: &str) -> Option<String> {
    pob::decoder(code).ok()
}

/// Personnage importé de chaque jeu. PoE 2 passe par Path of Building PoE 2
/// embarqué (`poe2_calc`), le moteur d'Augur en secours, PoE 1 par Path of
/// Building embarqué (`poe1_calc`). La cible de chaque jeu ne
/// sert qu'à l'écart.
#[derive(Default)]
struct Slots {
    poe2: Option<Charge>,
    poe1: Option<Charge>,
    poe2_cible: Option<Charge>,
    poe1_cible: Option<Charge>,
}

impl Slots {
    fn slot(&mut self, game: Game, role: Role) -> &mut Option<Charge> {
        match (game, role) {
            (Game::Poe2, Role::Actuel) => &mut self.poe2,
            (Game::Poe1, Role::Actuel) => &mut self.poe1,
            (Game::Poe2, Role::Cible) => &mut self.poe2_cible,
            (Game::Poe1, Role::Cible) => &mut self.poe1_cible,
        }
    }
}

#[derive(Default)]
pub struct CharacterState(Mutex<Slots>);

fn fichier(app: &AppHandle, game: Game, role: Role) -> Option<PathBuf> {
    let nom = match (game, role) {
        (Game::Poe2, Role::Actuel) => "personnage.json",
        (Game::Poe1, Role::Actuel) => "personnage-poe1.json",
        (Game::Poe2, Role::Cible) => "personnage-cible.json",
        (Game::Poe1, Role::Cible) => "personnage-poe1-cible.json",
    };
    app.path().app_data_dir().ok().map(|d| d.join(nom))
}

fn lire_code(game: Game, code: &str) -> Result<BuildPob, pob::ErreurPob> {
    match game {
        Game::Poe2 => pob::importer(code),
        Game::Poe1 => pob::importer_poe1(code),
    }
}

/// Résumé d'un build PoE 1 : la compétence principale de PoB, sans comparaison.
fn describe_poe1(build: &BuildPob, imported_at: String) -> CharacterInfo {
    let principale = build.competence_principale();
    let supports = build
        .groupe_principal
        .and_then(|i| build.groupes.get(i))
        .map(|gr| gr.supports().map(|g| g.nom.clone()).collect())
        .unwrap_or_default();
    CharacterInfo {
        summary: CharacterSummary {
            name: principale
                .map(|g| format!("Build {}", g.nom))
                .unwrap_or_else(|| "Build Path of Building".into()),
            class: build.classe_affichee().to_string(),
            level: build.niveau,
            league: String::new(),
            source: CharacterSource::PobCode,
        },
        imported_at,
        skill: principale.map(|g| GemInfo {
            name: g.nom.clone(),
            level: g.niveau,
            quality: g.qualite,
        }),
        supports,
        skill_supported: false,
        equipped_slots: build.objets.iter().map(|o| o.emplacement.clone()).collect(),
        passives: build.passifs.len(),
        tree_version: build.version_arbre.clone(),
        skills: Vec::new(),
        skill_chosen: false,
    }
}

fn describe_for(game: Game, build: &BuildPob, imported_at: String) -> CharacterInfo {
    match game {
        Game::Poe2 => describe(build, imported_at),
        Game::Poe1 => describe_poe1(build, imported_at),
    }
}

fn charger(app: &AppHandle, game: Game, role: Role) -> Option<Charge> {
    fichier(app, game, role)
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|b| serde_json::from_slice::<Fichier>(&b).ok())
        .and_then(|f| match lire_code(game, &f.code) {
            Ok(mut build) => {
                let choix = match (game, role) {
                    (Game::Poe2, Role::Actuel) => f
                        .competence
                        .as_ref()
                        .and_then(|c| appliquer_choix(&mut build, c)),
                    _ => None,
                };
                let info = describe_for(game, &build, f.imported_at);
                let xml = xml_pour(game, &f.code);
                Some(Charge {
                    build,
                    info,
                    xml,
                    choix,
                })
            }
            Err(e) => {
                log::warn!(
                    "{} {} enregistré illisible : {e}",
                    role.label(),
                    game.label()
                );
                None
            }
        })
}

/// Résumé d'un build importé.
pub fn describe(build: &BuildPob, imported_at: String) -> CharacterInfo {
    let comparee = competence_comparee(build);
    let skills = build
        .competences()
        .into_iter()
        .map(|(group, index, g)| SkillChoice {
            group,
            index,
            name: g.nom.clone(),
            level: g.niveau,
            selected: comparee.is_some_and(|(i, c, _)| i == group && std::ptr::eq(c, g)),
        })
        .collect();
    let supports = comparee
        .and_then(|(i, _, _)| build.groupes.get(i))
        .map(|gr| gr.supports().map(|g| g.nom.clone()).collect())
        .unwrap_or_default();
    CharacterInfo {
        summary: CharacterSummary {
            name: comparee
                .map(|(_, g, _)| format!("Build {}", g.nom))
                .unwrap_or_else(|| "Build Path of Building".into()),
            class: build.classe_affichee().to_string(),
            level: build.niveau,
            league: String::new(),
            source: CharacterSource::PobCode,
        },
        imported_at,
        skill: comparee.map(|(_, g, _)| GemInfo {
            name: g.nom.clone(),
            level: g.niveau,
            quality: g.qualite,
        }),
        supports,
        skill_supported: comparee.is_some_and(|(_, _, s)| s),
        equipped_slots: build.objets.iter().map(|o| o.emplacement.clone()).collect(),
        passives: build.passifs.len(),
        tree_version: build.version_arbre.clone(),
        skills,
        skill_chosen: build.principale_imposee,
    }
}

impl CharacterState {
    /// Relit les personnages enregistrés (un par jeu), s'il y en a.
    pub fn load(app: &AppHandle) -> Self {
        Self(Mutex::new(Slots {
            poe2: charger(app, Game::Poe2, Role::Actuel),
            poe1: charger(app, Game::Poe1, Role::Actuel),
            poe2_cible: charger(app, Game::Poe2, Role::Cible),
            poe1_cible: charger(app, Game::Poe1, Role::Cible),
        }))
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Slots> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Personnage du jeu actif.
    pub fn info(&self) -> Option<CharacterInfo> {
        self.info_role(Role::Actuel)
    }

    /// Personnage (actuel ou cible) du jeu actif.
    pub fn info_role(&self, role: Role) -> Option<CharacterInfo> {
        self.lock()
            .slot(crate::game::active(), role)
            .as_ref()
            .map(|c| c.info.clone())
    }

    /// Exécute `f` sur le build actuel (s'il y en a un) et la cible du jeu `game`,
    /// si la cible est importée.
    pub fn with_target<T>(
        &self,
        game: Game,
        f: impl FnOnce(Option<&BuildPob>, &BuildPob) -> T,
    ) -> Option<T> {
        let slots = self.lock();
        let (actuel, cible) = match game {
            Game::Poe2 => (&slots.poe2, &slots.poe2_cible),
            Game::Poe1 => (&slots.poe1, &slots.poe1_cible),
        };
        Some(f(actuel.as_ref().map(|c| &c.build), &cible.as_ref()?.build))
    }

    /// Exécute `f` sur le build actuel et la cible du jeu `game`, s'ils sont importés tous les deux.
    pub fn with_pair<T>(&self, game: Game, f: impl FnOnce(&BuildPob, &BuildPob) -> T) -> Option<T> {
        let slots = self.lock();
        let (actuel, cible) = match game {
            Game::Poe2 => (&slots.poe2, &slots.poe2_cible),
            Game::Poe1 => (&slots.poe1, &slots.poe1_cible),
        };
        Some(f(&actuel.as_ref()?.build, &cible.as_ref()?.build))
    }

    /// Personnage PoE 2 (overlay et moteur de calcul).
    pub fn summary(&self) -> Option<CharacterSummary> {
        self.lock().poe2.as_ref().map(|c| c.info.summary.clone())
    }

    /// XML du build PoE 2 importé (pour Path of Building PoE 2 embarqué).
    pub fn poe2_xml(&self) -> Option<String> {
        self.lock().poe2.as_ref().and_then(|c| c.xml.clone())
    }

    /// Compétence choisie pour Path of Building PoE 2 embarqué : groupe et
    /// effets acceptés (celui qui porte les dégâts d'abord).
    pub fn poe2_choix(&self) -> Option<pob_poe2::Choix> {
        let slots = self.lock();
        let choix = slots.poe2.as_ref()?.choix.as_ref()?;
        let alias = poe2_core::comparaison::donnees::gemmes()
            .alias
            .get(&choix.skill_id)
            .cloned();
        Some(pob_poe2::Choix {
            groupe: choix.groupe,
            ids: alias.into_iter().chain([choix.skill_id.clone()]).collect(),
        })
    }

    /// XML du build PoE 1 importé (pour Path of Building embarqué).
    pub fn poe1_xml(&self) -> Option<String> {
        self.lock().poe1.as_ref().and_then(|c| c.xml.clone())
    }

    /// Exécute `f` sur le build actuel (sans la cible) du jeu `game`.
    pub fn with_build_for<T>(&self, game: Game, f: impl FnOnce(&BuildPob) -> T) -> Option<T> {
        let slots = self.lock();
        let actuel = match game {
            Game::Poe2 => &slots.poe2,
            Game::Poe1 => &slots.poe1,
        };
        actuel.as_ref().map(|c| f(&c.build))
    }

    /// Exécute `f` sur le build PoE 2 chargé (pour le moteur de calcul).
    pub fn with_build<T>(&self, f: impl FnOnce(&BuildPob) -> T) -> Option<T> {
        self.lock().poe2.as_ref().map(|c| f(&c.build))
    }
}

/// Importe un code PoB pour le jeu actif, l'enregistre et prévient les fenêtres.
pub fn import(app: &AppHandle, code: &str) -> Result<CharacterInfo, String> {
    import_role(app, code, Role::Actuel)
}

/// Importe le personnage actuel ou la cible du jeu actif.
pub fn import_role(app: &AppHandle, code: &str, role: Role) -> Result<CharacterInfo, String> {
    let game = crate::game::active();
    let mut build =
        lire_code(game, code).map_err(|e| format!("Code Path of Building refusé : {e}."))?;
    // Un nouvel import du même build garde la compétence choisie, si elle y est encore.
    let precedent = match (game, role) {
        (Game::Poe2, Role::Actuel) => app
            .state::<CharacterState>()
            .lock()
            .poe2
            .as_ref()
            .and_then(|c| c.choix.clone()),
        _ => None,
    };
    let choix = precedent.and_then(|c| appliquer_choix(&mut build, &c));
    let imported_at = rfc3339_now();
    let info = describe_for(game, &build, imported_at.clone());
    let contenu = Fichier {
        code: code.trim().to_string(),
        imported_at,
        competence: choix.clone(),
    };
    ecrire(app, game, role, &contenu)?;
    *app.state::<CharacterState>().lock().slot(game, role) = Some(Charge {
        build,
        info: info.clone(),
        xml: match role {
            Role::Actuel => xml_pour(game, code),
            Role::Cible => None,
        },
        choix,
    });
    let _ = app.emit(role.event(), Some(&info));
    Ok(info)
}

fn ecrire(app: &AppHandle, game: Game, role: Role, contenu: &Fichier) -> Result<(), String> {
    let Some(path) = fichier(app, game, role) else {
        return Ok(());
    };
    path.parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| {
            let json = serde_json::to_vec_pretty(contenu).map_err(std::io::Error::other)?;
            std::fs::write(&path, json)
        })
        .map_err(|e| format!("{} non enregistré ({e}).", role.label()))
}

/// Choisit la compétence dont l'overlay compare le DPS (PoE 2, personnage
/// actuel). `None` : retour au choix automatique.
pub fn set_main_skill(
    app: &AppHandle,
    choix: Option<(usize, usize)>,
) -> Result<CharacterInfo, String> {
    let game = Game::Poe2;
    let role = Role::Actuel;
    let code = fichier(app, game, role)
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|b| serde_json::from_slice::<Fichier>(&b).ok())
        .ok_or_else(|| "Aucun personnage PoE 2 importé.".to_string())?;
    let mut build =
        lire_code(game, &code.code).map_err(|e| format!("Code Path of Building refusé : {e}."))?;
    let choix = match choix {
        None => None,
        Some((groupe, gemme)) => {
            let (_, _, g) = build
                .competences()
                .into_iter()
                .find(|(g, k, _)| *g == groupe && *k == gemme)
                .ok_or_else(|| "Compétence introuvable dans le build.".to_string())?;
            let voulu = ChoixCompetence {
                skill_id: g.skill_id.clone(),
                groupe,
                gemme,
            };
            Some(
                appliquer_choix(&mut build, &voulu)
                    .ok_or_else(|| "Compétence introuvable dans le build.".to_string())?,
            )
        }
    };
    let info = describe(&build, code.imported_at.clone());
    let xml = xml_pour(game, &code.code);
    ecrire(
        app,
        game,
        role,
        &Fichier {
            competence: choix.clone(),
            ..code
        },
    )?;
    *app.state::<CharacterState>().lock().slot(game, role) = Some(Charge {
        build,
        info: info.clone(),
        xml,
        choix,
    });
    if crate::game::active() == game {
        let _ = app.emit(role.event(), Some(&info));
    }
    Ok(info)
}

/// Oublie le personnage importé du jeu actif.
pub fn clear(app: &AppHandle) -> Result<(), String> {
    clear_role(app, Role::Actuel)
}

/// Oublie le personnage actuel ou la cible du jeu actif.
pub fn clear_role(app: &AppHandle, role: Role) -> Result<(), String> {
    let game = crate::game::active();
    if let Some(path) = fichier(app, game, role) {
        match std::fs::remove_file(&path) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("{} non supprimé ({e}).", role.label())),
        }
    }
    *app.state::<CharacterState>().lock().slot(game, role) = None;
    let _ = app.emit(role.event(), None::<CharacterInfo>);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build(groupes: &str, principal: u32) -> BuildPob {
        let xml = format!(
            r#"<PathOfBuilding2><Build level="90" className="Sorceress" ascendClassName="Stormweaver" mainSocketGroup="{principal}"/>
<Skills activeSkillSet="1"><SkillSet id="1">{groupes}</SkillSet></Skills></PathOfBuilding2>"#
        );
        pob::lire_xml(&xml).unwrap()
    }

    const ORB: &str = r#"<Skill enabled="true"><Gem nameSpec="Herald of Ash" skillId="HeraldOfAshPlayer" level="20"/></Skill>"#;
    const ARC: &str = r#"<Skill enabled="true"><Gem nameSpec="Arc" skillId="ArcPlayer" level="21" quality="20"/><Gem nameSpec="Zenith II" skillId="SupportZenithPlayerTwo"/></Skill>"#;

    #[test]
    fn prefere_l_archetype_verifie() {
        let b = build(&format!("{ORB}{ARC}"), 1);
        let info = describe(&b, "t".into());
        assert_eq!(info.skill.as_ref().unwrap().name, "Arc");
        assert!(info.skill_supported);
        assert_eq!(info.supports, vec!["Zenith II"]);
        assert_eq!(info.summary.name, "Build Arc");
        assert_eq!(info.summary.class, "Stormweaver");
        assert_eq!(info.summary.source, CharacterSource::PobCode);
    }

    #[test]
    fn liste_les_competences_et_respecte_le_choix() {
        let mut b = build(&format!("{ORB}{ARC}"), 1);
        let info = describe(&b, "t".into());
        let noms: Vec<_> = info.skills.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(noms, vec!["Herald of Ash", "Arc"]);
        assert!(info.skills[1].selected && !info.skills[0].selected);
        assert!(!info.skill_chosen);

        let choix = ChoixCompetence {
            skill_id: "HeraldOfAshPlayer".into(),
            groupe: 0,
            gemme: 0,
        };
        assert_eq!(appliquer_choix(&mut b, &choix), Some(choix.clone()));
        let info = describe(&b, "t".into());
        assert_eq!(info.skill.as_ref().unwrap().name, "Herald of Ash");
        assert!(info.skills[0].selected && info.skill_chosen);
    }

    #[test]
    fn retrouve_le_choix_apres_un_nouvel_import() {
        // Le build réimporté a un groupe de plus devant : Arc passe du groupe 1 au 2.
        let mut b = build(&format!("{ORB}{ORB}{ARC}"), 1);
        let ancien = ChoixCompetence {
            skill_id: "ArcPlayer".into(),
            groupe: 1,
            gemme: 0,
        };
        let nouveau = appliquer_choix(&mut b, &ancien).unwrap();
        assert_eq!(nouveau.groupe, 2);
        assert_eq!(b.competence_principale().unwrap().nom, "Arc");
        // Compétence disparue : retour au choix automatique.
        let mut b = build(ORB, 1);
        assert_eq!(appliquer_choix(&mut b, &ancien), None);
        assert!(!b.principale_imposee);
    }

    #[test]
    fn ancien_fichier_sans_choix() {
        let f: Fichier = serde_json::from_str(r#"{"code":"x","importedAt":"t"}"#).unwrap();
        assert!(f.competence.is_none());
    }

    #[test]
    fn garde_la_principale_si_aucun_archetype() {
        let b = build(ORB, 1);
        let info = describe(&b, "t".into());
        assert_eq!(info.skill.as_ref().unwrap().name, "Herald of Ash");
        assert!(!info.skill_supported);
    }
}
