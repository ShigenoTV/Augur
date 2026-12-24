//! Lecture d'un code d'export Path of Building PoE 2.
//!
//! Un code PoB est le XML du build compressé en zlib puis encodé en base64
//! « URL » (`-` et `_` à la place de `+` et `/`). On en tire ce dont Augur a
//! besoin pour comparer un objet au personnage : niveau, classe, compétence
//! principale (gemme, niveau, qualité, supports), objets équipés par
//! emplacement et passifs alloués.
//!
//! Le code est une entrée non fiable (collé par le joueur) : la taille du code
//! et celle du XML décompressé sont bornées, et rien ici ne panique.

use std::collections::BTreeMap;
use std::io::Read;

use base64::Engine as _;
use serde::Serialize;
use thiserror::Error;

/// Taille maximale d'un code accepté (un gros build fait ~50 Ko).
pub const TAILLE_MAX_CODE: usize = 2 * 1024 * 1024;
/// Taille maximale du XML décompressé.
pub const TAILLE_MAX_XML: u64 = 16 * 1024 * 1024;

/// Préfixe des stats des minions dans [`BuildPob::stats`] (« Minion:CombinedDPS »).
pub const PREFIXE_MINION: &str = "Minion:";

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ErreurPob {
    #[error("le code est vide")]
    Vide,
    #[error(
        "c'est un lien : ouvre-le et copie le code d'export (bouton « Copy » de pobb.in ou « Generate » de Path of Building)"
    )]
    Lien,
    #[error("le code est trop long ({0} caractères)")]
    TropLong(usize),
    #[error("ce n'est pas un code Path of Building (base64 invalide)")]
    Base64,
    #[error("ce n'est pas un code Path of Building (données compressées illisibles)")]
    Compression,
    #[error("le build décompressé dépasse la taille autorisée")]
    TropGros,
    #[error("XML du build illisible : {0}")]
    Xml(String),
    #[error("ce code vient de Path of Building pour PoE 1, pas pour PoE 2")]
    PoE1,
    #[error("ce code vient de Path of Building pour PoE 2, pas pour PoE 1")]
    PoE2,
    #[error("le build ne contient pas de section {0}")]
    SectionManquante(&'static str),
}

/// Gemme d'un groupe de compétences.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GemmePob {
    /// Nom affiché (« Arc », « Zenith II »).
    pub nom: String,
    /// Identifiant interne de la compétence (« ArcPlayer »).
    pub skill_id: String,
    pub niveau: u32,
    pub qualite: u32,
    pub support: bool,
    pub active: bool,
}

/// Un groupe de compétences (une gemme active et ses supports).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupePob {
    pub actif: bool,
    /// Emplacement d'objet qui fournit la compétence, s'il y en a un.
    pub emplacement: Option<String>,
    pub gemmes: Vec<GemmePob>,
}

impl GroupePob {
    /// Gemmes actives (non supports) du groupe.
    pub fn actives(&self) -> impl Iterator<Item = &GemmePob> {
        self.gemmes.iter().filter(|g| !g.support)
    }

    /// Supports activés du groupe.
    pub fn supports(&self) -> impl Iterator<Item = &GemmePob> {
        self.gemmes.iter().filter(|g| g.support && g.active)
    }
}

/// Objet équipé dans un emplacement du set d'objets actif.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjetPob {
    /// Emplacement PoB (« Weapon 1 », « Body Armour », « Ring 1 »…).
    pub emplacement: String,
    /// Rareté (« RARE », « UNIQUE »…).
    pub rarete: Option<String>,
    /// Nom de l'objet (rare ou unique) ou base (normal, magique).
    pub nom: Option<String>,
    /// Base de l'objet, si distincte du nom.
    pub base: Option<String>,
    /// Texte brut de l'objet tel que PoB l'enregistre.
    pub texte: String,
}

/// Ce qu'Augur retient d'un build Path of Building PoE 2.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildPob {
    pub niveau: u32,
    pub classe: String,
    pub ascendance: Option<String>,
    /// Groupes de compétences du set actif, dans l'ordre de PoB.
    pub groupes: Vec<GroupePob>,
    /// Index (0) du groupe principal dans `groupes`, s'il existe.
    pub groupe_principal: Option<usize>,
    /// Index (0) de la gemme principale parmi les gemmes actives du groupe principal.
    pub gemme_principale: usize,
    pub objets: Vec<ObjetPob>,
    /// Passifs alloués (identifiants de nœuds de l'arbre).
    pub passifs: Vec<u32>,
    /// Option choisie des passifs à choix multiple (nœud → `effectId`), lue dans
    /// `<Overrides><VariantOverride>` : tatouages et autres récompenses de quête,
    /// qui sont sur l'arbre depuis Path of Building PoE 2 v0.27.0.
    pub variantes: BTreeMap<u32, u32>,
    /// Version de l'arbre passif (« 0_4 »).
    pub version_arbre: Option<String>,
    /// Stats calculées par Path of Building (`<PlayerStat stat="Life"
    /// value="4210"/>`) : vie, résistances, EHP… Vide si l'export n'en a pas.
    /// Celles des minions (`<MinionStat>`) sont préfixées de [`PREFIXE_MINION`].
    pub stats: BTreeMap<String, f64>,
    /// Jeu d'armes retenu (1 à 3). Ses armes sont rangées en « Weapon 1 » et
    /// « Weapon 2 », celles des autres jeux en « … Swap » ou « … Set 3 ».
    pub jeu_armes: u8,
    /// La compétence principale a été choisie par le joueur dans Augur
    /// ([`BuildPob::imposer_competence`]) : elle est comparée telle quelle.
    pub principale_imposee: bool,
}

impl BuildPob {
    /// Clé d'un passif dans `data/arbre.json` : « nœud:effet » pour l'option
    /// choisie d'un passif à choix multiple, le nœud seul sinon.
    pub fn cle_passif(&self, id: u32) -> String {
        match self.variantes.get(&id) {
            Some(effet) => format!("{id}:{effet}"),
            None => id.to_string(),
        }
    }

    /// Gemme principale du build (celle que PoB affiche dans le panneau de calcul).
    pub fn competence_principale(&self) -> Option<&GemmePob> {
        let groupe = self.groupes.get(self.groupe_principal?)?;
        let mut actives = groupe.actives();
        let n = groupe.actives().count();
        if n == 0 {
            return None;
        }
        actives.nth(self.gemme_principale.min(n - 1))
    }

    /// Gemmes actives des groupes activés : (groupe, rang parmi les actives du
    /// groupe, gemme), dans l'ordre de PoB.
    pub fn competences(&self) -> Vec<(usize, usize, &GemmePob)> {
        self.groupes
            .iter()
            .enumerate()
            .filter(|(_, g)| g.actif)
            .flat_map(|(i, g)| {
                g.actives()
                    .enumerate()
                    .filter(|(_, gemme)| gemme.active)
                    .map(move |(k, gemme)| (i, k, gemme))
            })
            .collect()
    }

    /// Compétence choisie par le joueur : elle devient la principale et sera
    /// comparée telle quelle. `false` si le groupe ou la gemme n'existe pas.
    pub fn imposer_competence(&mut self, groupe: usize, gemme: usize) -> bool {
        let existe = self
            .groupes
            .get(groupe)
            .is_some_and(|g| g.actives().count() > gemme);
        if existe {
            self.groupe_principal = Some(groupe);
            self.gemme_principale = gemme;
            self.principale_imposee = true;
        }
        existe
    }

    /// Supports du groupe principal.
    pub fn supports_principaux(&self) -> Vec<&GemmePob> {
        self.groupe_principal
            .and_then(|i| self.groupes.get(i))
            .map(|g| g.supports().collect())
            .unwrap_or_default()
    }

    /// Objet équipé dans cet emplacement PoB.
    pub fn objet(&self, emplacement: &str) -> Option<&ObjetPob> {
        self.objets.iter().find(|o| o.emplacement == emplacement)
    }

    /// Classe affichée : l'ascendance si elle est choisie, sinon la classe.
    pub fn classe_affichee(&self) -> &str {
        self.ascendance.as_deref().unwrap_or(&self.classe)
    }
}

/// Décode un code d'export en XML.
pub fn decoder(code: &str) -> Result<String, ErreurPob> {
    let code = code.trim();
    if code.is_empty() {
        return Err(ErreurPob::Vide);
    }
    if code.starts_with("http://") || code.starts_with("https://") {
        return Err(ErreurPob::Lien);
    }
    if code.len() > TAILLE_MAX_CODE {
        return Err(ErreurPob::TropLong(code.len()));
    }
    // Espaces et retours à la ligne ajoutés par un copier-coller.
    let propre: String = code
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            '+' => '-',
            '/' => '_',
            c => c,
        })
        .collect();
    let propre = propre.trim_end_matches('=');
    let octets = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(propre)
        .map_err(|_| ErreurPob::Base64)?;
    let mut xml = String::new();
    let lu = flate2::read::ZlibDecoder::new(octets.as_slice())
        .take(TAILLE_MAX_XML + 1)
        .read_to_string(&mut xml)
        .map_err(|_| ErreurPob::Compression)?;
    if lu as u64 > TAILLE_MAX_XML {
        return Err(ErreurPob::TropGros);
    }
    Ok(xml)
}

/// Encode un XML en code d'export (pour les tests et les fixtures).
pub fn encoder(xml: &str) -> String {
    use std::io::Write;
    let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    // L'écriture dans un Vec ne peut pas échouer.
    let _ = e.write_all(xml.as_bytes());
    let octets = e.finish().unwrap_or_default();
    base64::engine::general_purpose::URL_SAFE.encode(octets)
}

/// Décode et lit un code d'export de Path of Building PoE 2.
pub fn importer(code: &str) -> Result<BuildPob, ErreurPob> {
    lire_xml(&decoder(code)?)
}

/// Décode et lit un code d'export de Path of Building PoE 1 (même format,
/// racine `<PathOfBuilding>`). Seul le résumé du personnage sert pour l'instant :
/// le moteur de calcul ne connaît que PoE 2.
pub fn importer_poe1(code: &str) -> Result<BuildPob, ErreurPob> {
    lire_xml_racine(&decoder(code)?, Racine::Poe1)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Racine {
    Poe1,
    Poe2,
}

fn attr_u32(n: roxmltree::Node, nom: &str) -> Option<u32> {
    n.attribute(nom).and_then(|v| v.trim().parse().ok())
}

fn attr_bool(n: roxmltree::Node, nom: &str, defaut: bool) -> bool {
    match n.attribute(nom) {
        Some("true") => true,
        Some("false") => false,
        _ => defaut,
    }
}

fn enfants<'a, 'i>(
    n: roxmltree::Node<'a, 'i>,
    nom: &'static str,
) -> impl Iterator<Item = roxmltree::Node<'a, 'i>> {
    n.children().filter(move |c| c.has_tag_name(nom))
}

/// Lit le XML d'un build PoB PoE 2.
pub fn lire_xml(xml: &str) -> Result<BuildPob, ErreurPob> {
    lire_xml_racine(xml, Racine::Poe2)
}

fn lire_xml_racine(xml: &str, attendue: Racine) -> Result<BuildPob, ErreurPob> {
    let doc = roxmltree::Document::parse(xml).map_err(|e| ErreurPob::Xml(e.to_string()))?;
    let racine = doc.root_element();
    let (bonne, autre, erreur) = match attendue {
        Racine::Poe2 => ("PathOfBuilding2", "PathOfBuilding", ErreurPob::PoE1),
        Racine::Poe1 => ("PathOfBuilding", "PathOfBuilding2", ErreurPob::PoE2),
    };
    if racine.has_tag_name(autre) {
        return Err(erreur);
    }
    if !racine.has_tag_name(bonne) {
        return Err(ErreurPob::Xml(format!(
            "racine inattendue « {} »",
            racine.tag_name().name()
        )));
    }

    let build = enfants(racine, "Build")
        .next()
        .ok_or(ErreurPob::SectionManquante("Build"))?;
    let niveau = attr_u32(build, "level").unwrap_or(1).clamp(1, 100);
    let classe = build.attribute("className").unwrap_or("").to_string();
    let ascendance = build
        .attribute("ascendClassName")
        .filter(|a| !a.is_empty() && *a != "None")
        .map(str::to_string);
    let socket_principal = attr_u32(build, "mainSocketGroup").unwrap_or(1);

    let (groupes, gemme_principale, jeux) = lire_competences(racine);
    let groupe_principal = (socket_principal as usize)
        .checked_sub(1)
        .filter(|&i| i < groupes.len());
    let gemme_principale = groupe_principal
        .and_then(|i| gemme_principale.get(i).copied())
        .unwrap_or(0);

    let (passifs, version_arbre, variantes) = lire_arbre(racine);
    // Stats des minions (`<MinionStat>`) rangées sous « Minion: » : pour une
    // compétence de minions, PoB y met le DPS et laisse celui du personnage à 0.
    let stats = enfants(build, "PlayerStat")
        .map(|n| (n, ""))
        .chain(enfants(build, "MinionStat").map(|n| (n, PREFIXE_MINION)))
        .filter_map(|(n, prefixe)| {
            let v: f64 = n.attribute("value")?.trim().parse().ok()?;
            v.is_finite()
                .then(|| (format!("{prefixe}{}", n.attribute("stat").unwrap_or("")), v))
        })
        .collect();

    let mut objets = lire_objets(racine, &passifs);
    let mut groupes = groupes;
    let jeu_armes = match attendue {
        Racine::Poe2 => {
            let jeu = choisir_jeu_armes(
                jeu_armes_actif(racine),
                groupe_principal.and_then(|i| jeux.get(i)),
                &objets,
            );
            ranger_jeu_armes(&mut objets, jeu);
            // Comme Path of Building : les compétences réservées à un autre jeu
            // d'armes ne comptent pas.
            for (g, j) in groupes.iter_mut().zip(&jeux) {
                if !j[usize::from(jeu) - 1] {
                    g.actif = false;
                }
            }
            jeu
        }
        Racine::Poe1 => 1,
    };

    Ok(BuildPob {
        niveau,
        classe,
        ascendance,
        groupes,
        groupe_principal,
        gemme_principale,
        objets,
        passifs,
        variantes,
        version_arbre,
        stats,
        jeu_armes,
        principale_imposee: false,
    })
}

/// Emplacement d'un jeu d'armes qui n'est pas celui retenu (« Weapon 1 Swap »,
/// « Weapon 2 Set 3 ») : il ne compte pas pour le personnage.
pub fn emplacement_de_rechange(emplacement: &str) -> bool {
    emplacement.ends_with(" Swap") || emplacement.ends_with(" Set 3")
}

/// Nom PoB d'une main dans un jeu d'armes (« Weapon 1 Swap » pour le jeu 2).
fn nom_main(main: &str, jeu: u8) -> String {
    match jeu {
        2 => format!("{main} Swap"),
        3 => format!("{main} Set 3"),
        _ => main.to_string(),
    }
}

/// Jeu d'armes actif enregistré par PoB (`weaponSet`, anciennement
/// `useSecondWeaponSet`), sur le set d'objets actif ou sur `<Items>`.
fn jeu_armes_actif(racine: roxmltree::Node) -> u8 {
    let Some(items) = enfants(racine, "Items").next() else {
        return 1;
    };
    let lire = |n: roxmltree::Node| {
        n.attribute("weaponSet")
            .and_then(|v| v.parse::<u8>().ok())
            .or_else(|| (n.attribute("useSecondWeaponSet") == Some("true")).then_some(2))
    };
    let set_actif = items.attribute("activeItemSet").unwrap_or("1");
    enfants(items, "ItemSet")
        .find(|s| s.attribute("id") == Some(set_actif))
        .and_then(lire)
        .or_else(|| lire(items))
        .filter(|j| (1..=3).contains(j))
        .unwrap_or(1)
}

/// Jeu d'armes du calcul : celui de PoB (le jeu actif, sauf si la compétence
/// principale lui est interdite). Si ce jeu n'a aucune arme et qu'un autre en
/// a, c'est forcément avec celui-là que le personnage se bat (import du jeu
/// avec les armes rangées sur le jeu 2, par exemple).
fn choisir_jeu_armes(actif: u8, principal: Option<&[bool; 3]>, objets: &[ObjetPob]) -> u8 {
    let mut jeu = actif;
    if let Some(p) = principal
        && !p[usize::from(actif) - 1]
        && let Some(i) = p.iter().position(|&ok| ok)
    {
        jeu = i as u8 + 1;
    }
    let arme = |j: u8| {
        ["Weapon 1", "Weapon 2"]
            .iter()
            .any(|m| objets.iter().any(|o| o.emplacement == nom_main(m, j)))
    };
    if !arme(jeu)
        && let Some(autre) = (1..=3).find(|&j| arme(j))
    {
        jeu = autre;
    }
    jeu
}

/// Range les armes du jeu retenu en « Weapon 1 » et « Weapon 2 » (ce que lit
/// tout le reste d'Augur), et celles du jeu 1 à la place qu'il libère.
fn ranger_jeu_armes(objets: &mut [ObjetPob], jeu: u8) {
    if jeu == 1 {
        return;
    }
    for o in objets.iter_mut() {
        for main in ["Weapon 1", "Weapon 2"] {
            let rechange = nom_main(main, jeu);
            if o.emplacement == rechange {
                o.emplacement = main.to_string();
            } else if o.emplacement == main {
                o.emplacement = rechange;
            }
        }
    }
    objets.sort_by(|a, b| a.emplacement.cmp(&b.emplacement));
}

/// Groupes du set de compétences actif, et pour chacun l'index de sa gemme
/// active principale (`mainActiveSkill`, 1 dans PoB) et les jeux d'armes où il
/// est utilisable (`set1` à `set3`, tous par défaut).
fn lire_competences(racine: roxmltree::Node) -> (Vec<GroupePob>, Vec<usize>, Vec<[bool; 3]>) {
    let Some(skills) = enfants(racine, "Skills").next() else {
        return (Vec::new(), Vec::new(), Vec::new());
    };
    let set_actif = skills.attribute("activeSkillSet").unwrap_or("1");
    // Anciens builds : les <Skill> sont directement sous <Skills>.
    let conteneur = enfants(skills, "SkillSet")
        .find(|s| s.attribute("id") == Some(set_actif))
        .or_else(|| enfants(skills, "SkillSet").next())
        .unwrap_or(skills);

    let mut groupes = Vec::new();
    let mut principales = Vec::new();
    let mut jeux = Vec::new();
    for skill in enfants(conteneur, "Skill") {
        jeux.push([
            attr_bool(skill, "set1", true),
            attr_bool(skill, "set2", true),
            attr_bool(skill, "set3", true),
        ]);
        let gemmes = enfants(skill, "Gem")
            .map(|g| {
                let skill_id = g.attribute("skillId").unwrap_or("").to_string();
                let gem_id = g.attribute("gemId").unwrap_or("");
                GemmePob {
                    // Compétence sans gemme (Thorns, accordée par un objet ou
                    // un passif) : nom vide, on prend le libellé du groupe.
                    nom: [
                        g.attribute("nameSpec"),
                        skill.attribute("label"),
                        skill.attribute("source"),
                    ]
                    .into_iter()
                    .flatten()
                    .find(|n| !n.is_empty())
                    .map(str::to_string)
                    .unwrap_or_else(|| {
                        skill_id
                            .strip_suffix("Player")
                            .unwrap_or(&skill_id)
                            .to_string()
                    }),
                    support: skill_id.starts_with("Support") || gem_id.contains("/SupportGem"),
                    skill_id,
                    niveau: attr_u32(g, "level").unwrap_or(1),
                    qualite: attr_u32(g, "quality").unwrap_or(0),
                    active: attr_bool(g, "enabled", true),
                }
            })
            .collect();
        principales.push(
            attr_u32(skill, "mainActiveSkill")
                .unwrap_or(1)
                .saturating_sub(1) as usize,
        );
        groupes.push(GroupePob {
            actif: attr_bool(skill, "enabled", true),
            emplacement: skill
                .attribute("slot")
                .filter(|s| !s.is_empty())
                .map(str::to_string),
            gemmes,
        });
    }
    (groupes, principales, jeux)
}

/// Spec actif de l'arbre.
fn spec_actif<'a, 'i>(racine: roxmltree::Node<'a, 'i>) -> Option<roxmltree::Node<'a, 'i>> {
    let tree = enfants(racine, "Tree").next()?;
    let actif: usize = attr_u32(tree, "activeSpec").unwrap_or(1).max(1) as usize;
    enfants(tree, "Spec")
        .nth(actif - 1)
        .or_else(|| enfants(tree, "Spec").next())
}

/// Passifs du spec actif, sa version d'arbre et les options choisies des
/// passifs à choix multiple.
fn lire_arbre(racine: roxmltree::Node) -> (Vec<u32>, Option<String>, BTreeMap<u32, u32>) {
    let Some(spec) = spec_actif(racine) else {
        return (Vec::new(), None, BTreeMap::new());
    };
    let variantes = enfants(spec, "Overrides")
        .flat_map(|o| enfants(o, "VariantOverride"))
        .filter_map(|v| Some((attr_u32(v, "nodeId")?, attr_u32(v, "effectId")?)))
        .collect();
    let passifs = spec
        .attribute("nodes")
        .unwrap_or("")
        .split(',')
        .filter_map(|n| n.trim().parse().ok())
        .collect();
    (
        passifs,
        spec.attribute("treeVersion").map(str::to_string),
        variantes,
    )
}

/// Texte d'un <Item> : le premier nœud texte ; les <ModRange> suivent.
fn texte_item(item: roxmltree::Node) -> String {
    let texte: String = item
        .children()
        .filter(|c| c.is_text())
        .filter_map(|c| c.text())
        .collect::<Vec<_>>()
        .join("\n");
    texte
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Objets équipés dans le set d'objets actif (emplacements vides ignorés),
/// plus les joyaux sertis dans l'arbre (« Jewel <nœud> »).
fn lire_objets(racine: roxmltree::Node, passifs: &[u32]) -> Vec<ObjetPob> {
    let Some(items) = enfants(racine, "Items").next() else {
        return Vec::new();
    };
    let item = |id: &str| {
        enfants(items, "Item")
            .find(|i| i.attribute("id") == Some(id))
            .map(texte_item)
    };
    let set_actif = items.attribute("activeItemSet").unwrap_or("1");
    let set = enfants(items, "ItemSet")
        .find(|s| s.attribute("id") == Some(set_actif))
        .or_else(|| enfants(items, "ItemSet").next());
    let mut objets: Vec<ObjetPob> = set
        .into_iter()
        .flat_map(|set| enfants(set, "Slot"))
        .filter_map(|slot| {
            let id = slot.attribute("itemId").filter(|i| *i != "0")?;
            let emplacement = slot.attribute("name")?.to_string();
            Some(entete_objet(emplacement, item(id)?))
        })
        .collect();
    if let Some(spec) = spec_actif(racine) {
        for socket in enfants(spec, "Sockets").flat_map(|s| enfants(s, "Socket")) {
            let (Some(noeud), Some(id)) = (attr_u32(socket, "nodeId"), socket.attribute("itemId"))
            else {
                continue;
            };
            if id == "0" || !passifs.contains(&noeud) {
                continue;
            }
            if let Some(texte) = item(id) {
                objets.push(entete_objet(format!("Jewel {noeud}"), texte));
            }
        }
    }
    objets.sort_by(|a, b| a.emplacement.cmp(&b.emplacement));
    objets
}

fn entete_objet(emplacement: String, texte: String) -> ObjetPob {
    let mut lignes = texte.lines();
    let mut rarete = None;
    let mut premiere = lignes.next();
    if let Some(r) = premiere.and_then(|l| l.strip_prefix("Rarity:")) {
        rarete = Some(r.trim().to_uppercase());
        premiere = lignes.next();
    }
    let nom = premiere.map(str::to_string);
    // Rares et uniques : nom puis base ; normaux et magiques : base seule.
    let base = match rarete.as_deref() {
        Some("RARE") | Some("UNIQUE") | Some("RELIC") => lignes.next().map(str::to_string),
        _ => None,
    };
    ObjetPob {
        emplacement,
        rarete,
        nom,
        base,
        texte,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<PathOfBuilding2>
  <Build level="92" className="Witch" ascendClassName="Infernalist" mainSocketGroup="2" targetVersion="0_1">
    <PlayerStat stat="TotalDPS" value="1234"/>
    <MinionStat stat="CombinedDPS" value="56"/>
  </Build>
  <Tree activeSpec="2">
    <Spec nodes="1,2,3" treeVersion="0_3"/>
    <Spec nodes="47359, 18348,29240" treeVersion="0_4">
      <Sockets><Socket nodeId="18348" itemId="3"/><Socket nodeId="999" itemId="2"/></Sockets>
      <Overrides><VariantOverride nodeId="29240" effectId="47471"/><AttributeOverride strNodes="" dexNodes="" intNodes=""/></Overrides>
    </Spec>
  </Tree>
  <Skills activeSkillSet="1">
    <SkillSet id="1">
      <Skill enabled="true" mainActiveSkill="1">
        <Gem nameSpec="Frost Wall" skillId="FrostWallPlayer" gemId="Metadata/Items/Gems/SkillGemFrostWall" level="20" quality="20" enabled="true"/>
      </Skill>
      <Skill enabled="true" mainActiveSkill="1" slot="">
        <Gem nameSpec="Arc" skillId="ArcPlayer" gemId="Metadata/Items/Gems/SkillGemArc" level="21" quality="20" enabled="true"/>
        <Gem nameSpec="Zenith II" skillId="SupportZenithPlayerTwo" gemId="Metadata/Items/Gem/SupportGemZenithTwo" level="1" quality="0" enabled="true"/>
        <Gem nameSpec="Pinpoint Critical" skillId="SupportPinpointCriticalPlayer" gemId="Metadata/Items/Gems/SupportGemPinpointCritical" level="1" quality="0" enabled="false"/>
      </Skill>
    </SkillSet>
  </Skills>
  <Items activeItemSet="1">
    <Item id="1">
      Rarity: RARE
Vengeance Song
Dueling Wand
Item Level: 82
Quality: 20
Implicits: 0
104% increased Lightning Damage
52% increased Critical Hit Chance for Spells
      <ModRange range="0.5" id="1"/>
    </Item>
    <Item id="2">
      Rarity: MAGIC
Sapphire Ring of the Hare
+20% to Cold Resistance
    </Item>
    <Item id="3">
      Rarity: RARE
Storm Eye
Sapphire
Implicits: 0
12% increased Lightning Damage
    </Item>
    <ItemSet id="1">
      <Slot name="Weapon 1" itemId="1"/>
      <Slot name="Ring 1" itemId="2"/>
      <Slot name="Ring 2" itemId="0"/>
    </ItemSet>
  </Items>
</PathOfBuilding2>"#;

    #[test]
    fn aller_retour_code() {
        let code = encoder(XML);
        assert_eq!(decoder(&code).unwrap(), XML);
        // Copier-coller avec retours à la ligne et sans remplissage.
        let coupe = format!("  {}\n{}  ", &code[..10], code[10..].trim_end_matches('='));
        assert_eq!(decoder(&coupe).unwrap(), XML);
    }

    #[test]
    fn lit_le_build() {
        let b = importer(&encoder(XML)).unwrap();
        assert_eq!(b.niveau, 92);
        assert_eq!(b.classe_affichee(), "Infernalist");
        assert_eq!(b.passifs, vec![47359, 18348, 29240]);
        assert_eq!(b.variantes, BTreeMap::from([(29240, 47471)]));
        assert_eq!(b.cle_passif(29240), "29240:47471");
        assert_eq!(b.cle_passif(47359), "47359");
        assert_eq!(b.version_arbre.as_deref(), Some("0_4"));
        assert_eq!(b.stats.get("TotalDPS"), Some(&1234.0));
        assert_eq!(b.stats.get("Minion:CombinedDPS"), Some(&56.0));
        let arc = b.competence_principale().unwrap();
        assert_eq!((arc.nom.as_str(), arc.niveau, arc.qualite), ("Arc", 21, 20));
        let supports: Vec<_> = b
            .supports_principaux()
            .iter()
            .map(|g| g.nom.as_str())
            .collect();
        assert_eq!(supports, vec!["Zenith II"]);
        assert_eq!(b.objets.len(), 3);
        assert_eq!(
            b.objet("Jewel 18348").unwrap().nom.as_deref(),
            Some("Storm Eye")
        );
        let arme = b.objet("Weapon 1").unwrap();
        assert_eq!(arme.nom.as_deref(), Some("Vengeance Song"));
        assert_eq!(arme.base.as_deref(), Some("Dueling Wand"));
        assert!(
            arme.texte
                .ends_with("52% increased Critical Hit Chance for Spells")
        );
        assert!(!arme.texte.contains("ModRange"));
        let bague = b.objet("Ring 1").unwrap();
        assert_eq!(bague.rarete.as_deref(), Some("MAGIC"));
        assert_eq!(bague.base, None);
    }

    #[test]
    fn refuse_les_entrees_invalides() {
        assert_eq!(decoder("  "), Err(ErreurPob::Vide));
        assert_eq!(decoder("https://pobb.in/abc"), Err(ErreurPob::Lien));
        assert_eq!(decoder("pas du base64 !"), Err(ErreurPob::Base64));
        assert_eq!(decoder("aGVsbG8"), Err(ErreurPob::Compression));
        assert_eq!(
            importer(&encoder("<PathOfBuilding><Build/></PathOfBuilding>")),
            Err(ErreurPob::PoE1)
        );
        assert_eq!(
            importer(&encoder("<PathOfBuilding2/>")),
            Err(ErreurPob::SectionManquante("Build"))
        );
        assert!(matches!(importer(&encoder("<a")), Err(ErreurPob::Xml(_))));
    }

    #[test]
    fn lit_un_build_poe1() {
        let xml = r#"<PathOfBuilding>
  <Build level="94" className="Templar" ascendClassName="Hierophant" mainSocketGroup="1" targetVersion="3_0"/>
  <Tree activeSpec="1"><Spec nodes="1,2" treeVersion="3_26"/></Tree>
  <Skills activeSkillSet="1"><SkillSet id="1">
    <Skill enabled="true" mainActiveSkill="1" slot="Body Armour">
      <Gem nameSpec="Arc" skillId="Arc" gemId="Metadata/Items/Gems/SkillGemArc" level="20" quality="20" enabled="true"/>
      <Gem nameSpec="Lightning Penetration" skillId="SupportLightningPenetration" gemId="Metadata/Items/Gems/SupportGemLightningPenetration" level="20" quality="0" enabled="true"/>
    </Skill>
  </SkillSet></Skills>
</PathOfBuilding>"#;
        let b = importer_poe1(&encoder(xml)).unwrap();
        assert_eq!((b.niveau, b.classe.as_str()), (94, "Templar"));
        assert_eq!(
            b.competence_principale().map(|g| g.nom.as_str()),
            Some("Arc")
        );
        assert_eq!(b.groupes[0].supports().count(), 1);
        assert_eq!(b.version_arbre.as_deref(), Some("3_26"));
        assert_eq!(
            importer_poe1(&encoder("<PathOfBuilding2><Build/></PathOfBuilding2>")),
            Err(ErreurPob::PoE2)
        );
    }

    #[test]
    fn borne_le_xml_decompresse() {
        let enorme = "a".repeat(TAILLE_MAX_XML as usize + 10);
        assert_eq!(decoder(&encoder(&enorme)), Err(ErreurPob::TropGros));
    }

    #[test]
    fn build_sans_competences_ni_objets() {
        let b = importer(&encoder(
            r#"<PathOfBuilding2><Build level="1" className="Monk"/></PathOfBuilding2>"#,
        ))
        .unwrap();
        assert_eq!(b.competence_principale(), None);
        assert!(b.objets.is_empty() && b.passifs.is_empty());
        assert_eq!(b.classe_affichee(), "Monk");
    }

    #[test]
    fn competence_sans_gemme_nommee_par_son_groupe() {
        let b = lire_xml(
            r#"<PathOfBuilding2><Build level="56" className="Duelist"/><Skills activeSkillSet="1"><SkillSet id="1">
<Skill enabled="true" label="Thorns" source="Thorns"><Gem nameSpec="" skillId="ThornsPlayer" level="1"/></Skill>
<Skill enabled="true"><Gem nameSpec="" skillId="FooPlayer" level="1"/></Skill>
</SkillSet></Skills></PathOfBuilding2>"#,
        )
        .unwrap();
        let noms: Vec<_> = b
            .competences()
            .iter()
            .map(|(_, _, g)| g.nom.clone())
            .collect();
        assert_eq!(noms, vec!["Thorns", "Foo"]);
    }

    /// Build à deux groupes (`set1`… sur chacun) et des armes rangées par jeu.
    fn build_jeux(items_attr: &str, groupes: [&str; 2], principal: u32, slots: &str) -> BuildPob {
        lire_xml(&format!(
            r#"<PathOfBuilding2><Build level="52" className="Duelist" mainSocketGroup="{principal}"/>
<Skills activeSkillSet="1"><SkillSet id="1">
<Skill enabled="true" {}><Gem nameSpec="Parry" skillId="ParryPlayer" level="1"/></Skill>
<Skill enabled="true" {}><Gem nameSpec="War Banner" skillId="WarBannerReservationPlayer" level="12"/></Skill>
</SkillSet></Skills>
<Items activeItemSet="1" {items_attr}>
<Item id="1">Rarity: RARE
Gloom Fang
Skinning Knife
Implicits: 0
Adds 10 to 20 Physical Damage
</Item>
<Item id="2">Rarity: RARE
Rune Edge
Obsidian Dagger
Implicits: 0
59% increased Physical Damage
</Item>
<Item id="3">Rarity: RARE
Old Staff
Gnarled Quarterstaff
Implicits: 0
</Item>
<ItemSet id="1" {items_attr}>{slots}</ItemSet></Items></PathOfBuilding2>"#,
            groupes[0], groupes[1]
        ))
        .unwrap()
    }

    fn arme(b: &BuildPob, emplacement: &str) -> Option<String> {
        b.objet(emplacement).and_then(|o| o.nom.clone())
    }

    #[test]
    fn armes_du_jeu_2_quand_le_jeu_1_est_vide() {
        // Import du jeu : jeu actif 1, mais les armes sont sur le jeu 2.
        let b = build_jeux(
            r#"weaponSet="1""#,
            ["", ""],
            2,
            r#"<Slot name="Weapon 1" itemId="0"/><Slot name="Weapon 1 Swap" itemId="1"/>
<Slot name="Weapon 2" itemId="0"/><Slot name="Weapon 2 Swap" itemId="2"/>"#,
        );
        assert_eq!(b.jeu_armes, 2);
        assert_eq!(arme(&b, "Weapon 1").as_deref(), Some("Gloom Fang"));
        assert_eq!(arme(&b, "Weapon 2").as_deref(), Some("Rune Edge"));
        assert!(b.objet("Weapon 1 Swap").is_none());
    }

    #[test]
    fn jeu_actif_de_pob() {
        let slots = r#"<Slot name="Weapon 1" itemId="3"/><Slot name="Weapon 1 Swap" itemId="1"/>
<Slot name="Weapon 2 Swap" itemId="2"/>"#;
        let b = build_jeux(r#"weaponSet="2""#, ["", ""], 1, slots);
        assert_eq!(b.jeu_armes, 2);
        assert_eq!(arme(&b, "Weapon 1").as_deref(), Some("Gloom Fang"));
        // Le bâton du jeu 1 passe en rechange et ne compte plus.
        assert_eq!(arme(&b, "Weapon 1 Swap").as_deref(), Some("Old Staff"));
        assert!(emplacement_de_rechange("Weapon 1 Swap"));
        assert!(emplacement_de_rechange("Weapon 2 Set 3"));
        assert!(!emplacement_de_rechange("Weapon 1"));

        // Ancien attribut.
        let b = build_jeux(r#"useSecondWeaponSet="true""#, ["", ""], 1, slots);
        assert_eq!(b.jeu_armes, 2);

        // Sans attribut, le jeu 1 s'il a une arme.
        let b = build_jeux("", ["", ""], 1, slots);
        assert_eq!(b.jeu_armes, 1);
        assert_eq!(arme(&b, "Weapon 1").as_deref(), Some("Old Staff"));
    }

    #[test]
    fn competence_principale_reservee_a_un_jeu() {
        let slots = r#"<Slot name="Weapon 1" itemId="3"/><Slot name="Weapon 1 Swap" itemId="1"/>"#;
        // Parry (principale) interdite au jeu 1 actif : PoB calcule sur le jeu 2.
        let b = build_jeux(
            r#"weaponSet="1""#,
            [r#"set1="false""#, r#"set2="false""#],
            1,
            slots,
        );
        assert_eq!(b.jeu_armes, 2);
        assert_eq!(arme(&b, "Weapon 1").as_deref(), Some("Gloom Fang"));
        // War Banner, réservée au jeu 1, ne compte plus.
        assert!(b.groupes[0].actif);
        assert!(!b.groupes[1].actif);
    }

    #[test]
    fn poe1_garde_ses_emplacements() {
        let b = importer_poe1(&encoder(
            r#"<PathOfBuilding><Build level="90" className="Duelist"/>
<Items activeItemSet="1" useSecondWeaponSet="true"><Item id="1">Rarity: RARE
X
Rusted Sword
</Item><ItemSet id="1"><Slot name="Weapon 1 Swap" itemId="1"/></ItemSet></Items></PathOfBuilding>"#,
        ))
        .unwrap();
        assert_eq!(b.jeu_armes, 1);
        assert!(b.objet("Weapon 1 Swap").is_some());
    }
}
