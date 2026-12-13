//! Coffres de PoE 1 : relevé des onglets choisis et valeur au prix poe.ninja.
//!
//! Voie non officielle validée par Max le 14/11/2026 (usage personnel) : les
//! anciens points d'accès du site (`character-window/get-stash-items`) avec la
//! session `POESESSID` du joueur. Garde-fous :
//! - la session est lue dans le Gestionnaire d'identification Windows
//!   ([`crate::secret`]) et n'est envoyée qu'à `www.pathofexile.com`, sans suivre
//!   de redirection ;
//! - lecture seule, un onglet à la fois, une pause de [`PAUSE`] entre deux
//!   requêtes, au plus [`MAX_ONGLETS`] onglets suivis ;
//! - limites renvoyées par le site suivies (`X-Rate-Limit-*` via `augur-ratelimit`) ;
//! - arrêt au premier refus (403, 429) avec un message clair, et plus aucune
//!   requête avant la fin du délai donné par le site (`Retry-After`) ;
//! - un relevé ne garde que des noms d'objets, des quantités et des valeurs
//!   (`coffres-poe1.json`), jamais la session.

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use augur_ratelimit::{BudgetManager, Priority, parse_policy_from_pairs};
use poe2_core::poe1::coffre::{self, Ecart, Onglet, PointHistorique, Releve};
use poe2_core::poe1::ninja;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager};

use crate::contracts::{AppError, ErrorCode, app_error};
use crate::game::Game;
use crate::settings::SettingsStore;

/// Événement émis après chaque relevé (charge : [`StashStatus`]).
pub const EVENT_CHANGED: &str = "augur://poe1-stash";

/// Pause entre deux requêtes au site (la limite du site tourne autour de
/// 30 requêtes par minute pour les coffres).
const PAUSE: Duration = Duration::from_millis(2500);
/// Onglets suivis au plus.
pub const MAX_ONGLETS: usize = 20;
/// Seule adresse à qui la session est envoyée.
const SITE: &str = "https://www.pathofexile.com/character-window/get-stash-items";
/// Attente maximale d'un créneau libre dans les limites du site.
const ATTENTE_MAX: Duration = Duration::from_secs(30);
/// Pause après un 429 sans `Retry-After`.
const PAUSE_REFUS: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Fichier {
    precedent: Option<Releve>,
    dernier: Option<Releve>,
    /// Valeur de chaque relevé (absent des fichiers d'avant la v0.1.44).
    historique: Vec<PointHistorique>,
}

#[derive(Default)]
pub struct Poe1Stash {
    releves: Mutex<Fichier>,
    occupe: AtomicBool,
    /// Relevé automatique arrêté par une erreur : session Ledger (son début)
    /// et message. Un relevé réussi le relance.
    auto_erreur: Mutex<Option<(String, String)>>,
    /// Limites du site (`X-Rate-Limit-*`), partagées par tous les relevés.
    budget: BudgetManager,
    /// Pas de requête avant cet instant (429 du site, durée de `Retry-After`).
    pause: Mutex<Option<Instant>>,
}

/// Intervalle entre deux vérifications du relevé automatique.
const AUTO_CHECK: Duration = Duration::from_secs(20);

/// Vrai quand le relevé automatique est dû (`minutes` à 0 : jamais).
pub fn auto_due(minutes: u32, since_last: Duration) -> bool {
    minutes > 0 && since_last >= Duration::from_secs(u64::from(minutes) * 60)
}

/// État affiché par la carte « Coffres PoE 1 ».
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StashStatus {
    pub account: Option<String>,
    pub has_session: bool,
    pub league: String,
    pub tabs: Vec<u32>,
    pub busy: bool,
    pub last: Option<Releve>,
    pub previous: Option<Releve>,
    /// Gain du dernier relevé sur le précédent, en Chaos.
    pub gain: Option<f64>,
    /// Objets qui ont le plus bougé entre les deux relevés.
    pub changes: Vec<Ecart>,
    /// Intervalle du relevé automatique pendant une session Ledger (0 : coupé).
    pub auto_minutes: u32,
    /// Relevé automatique arrêté pour la session en cours, et pourquoi.
    pub auto_error: Option<String>,
    /// Valeur des relevés de la ligue des coffres, du plus ancien au plus récent.
    pub history: Vec<PointHistorique>,
}

fn fichier(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_data_dir()
        .ok()
        .map(|d| d.join("coffres-poe1.json"))
}

impl Poe1Stash {
    pub fn load(app: &AppHandle) -> Self {
        let mut f: Fichier = fichier(app)
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        // Fichier d'avant l'historique : on repart des deux derniers relevés.
        if f.historique.is_empty() {
            for r in [&f.precedent, &f.dernier].into_iter().flatten() {
                coffre::ajouter_historique(&mut f.historique, r);
            }
        }
        Self {
            releves: Mutex::new(f),
            occupe: AtomicBool::new(false),
            auto_erreur: Mutex::new(None),
            budget: BudgetManager::default(),
            pause: Mutex::new(None),
        }
    }

    /// Secondes restantes de la pause demandée par le site, s'il y en a une.
    fn pause_restante(&self) -> Option<u64> {
        let mut g = self.pause.lock().unwrap_or_else(|e| e.into_inner());
        match *g {
            Some(fin) if fin > Instant::now() => Some((fin - Instant::now()).as_secs().max(1)),
            _ => {
                *g = None;
                None
            }
        }
    }

    fn pause_pour(&self, duree: Duration) {
        *self.pause.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now() + duree);
    }

    fn enregistrer(&self, app: &AppHandle, f: &Fichier) {
        if let Some(p) = fichier(app) {
            let ecrit = p
                .parent()
                .map_or(Ok(()), std::fs::create_dir_all)
                .and_then(|()| {
                    std::fs::write(
                        &p,
                        serde_json::to_vec_pretty(f).map_err(std::io::Error::other)?,
                    )
                });
            if let Err(e) = ecrit {
                log::warn!("relevé des coffres non enregistré : {e}");
            }
        }
    }
}

pub fn status(app: &AppHandle) -> StashStatus {
    let settings = app.state::<SettingsStore>().get();
    let state = app.state::<Poe1Stash>();
    let f = state
        .releves
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let (gain, changes) = match (&f.precedent, &f.dernier) {
        (Some(a), Some(b)) if a.ligue == b.ligue => {
            let (g, mut e) = coffre::difference(a, b);
            e.truncate(12);
            (Some(g), e)
        }
        _ => (None, Vec::new()),
    };
    let league = settings.league_for(Game::Poe1).to_string();
    let history = f
        .historique
        .iter()
        .filter(|p| p.ligue == league)
        .cloned()
        .collect();
    StashStatus {
        account: settings.poe1.account.clone(),
        has_session: crate::secret::lire().is_some(),
        league,
        tabs: settings.poe1.stash_tabs.clone(),
        busy: state.occupe.load(Ordering::Relaxed),
        last: f.dernier,
        previous: f.precedent,
        gain,
        changes,
        auto_minutes: settings.stash_auto_minutes(),
        auto_error: state
            .auto_erreur
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .map(|(_, m)| m.clone()),
        history,
    }
}

/// Change l'intervalle du relevé automatique (0 : coupé).
pub fn set_auto(app: &AppHandle, minutes: u32) -> Result<StashStatus, AppError> {
    let minutes = crate::settings::clamp_stash_auto(minutes);
    app.state::<SettingsStore>()
        .update(app, |s| s.poe1.stash_auto_minutes = Some(minutes))
        .map_err(|e| erreur(format!("Réglage non enregistré ({e}).")))?;
    let s = status(app);
    let _ = app.emit(EVENT_CHANGED, &s);
    Ok(s)
}

/// Relevé automatique des coffres pendant une session Atlas Ledger (PoE 1),
/// pour que le gain de la session se mette à jour seul. Même voie et mêmes
/// limites qu'un relevé à la main ; au premier échec (refus du site, session
/// expirée), il s'arrête jusqu'à la session suivante.
pub fn spawn_auto(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(AUTO_CHECK).await;
            if crate::game::active() != Game::Poe1 {
                continue;
            }
            let settings = app.state::<SettingsStore>().get();
            let minutes = settings.stash_auto_minutes();
            let Some((session, age)) = app.state::<crate::ledger::LedgerState>().stash_age() else {
                continue;
            };
            let state = app.state::<Poe1Stash>();
            let arrete = {
                let mut g = state.auto_erreur.lock().unwrap_or_else(|e| e.into_inner());
                // Arrêt d'une session précédente : on repart.
                if g.as_ref().is_some_and(|(s, _)| *s != session) {
                    *g = None;
                }
                g.is_some()
            };
            if arrete
                || !auto_due(minutes, age)
                || state.occupe.load(Ordering::Relaxed)
                || settings.poe1.stash_tabs.is_empty()
                || identifiants(&app).is_err()
            {
                continue;
            }
            if let Err(e) = relever(&app).await {
                log::warn!("relevé automatique des coffres arrêté : {}", e.message);
                *state.auto_erreur.lock().unwrap_or_else(|e| e.into_inner()) =
                    Some((session, e.message));
                let _ = app.emit(EVENT_CHANGED, status(&app));
            }
        }
    });
}

fn erreur(message: impl Into<String>) -> AppError {
    app_error(ErrorCode::Internal, message.into())
}

/// Refus pour limite du site : plus aucune lecture pendant `secondes`.
fn limite(secondes: u64) -> AppError {
    let mut e = app_error(
        ErrorCode::RateLimited,
        format!("pathofexile.com limite les lectures : réessaie dans {secondes} secondes."),
    );
    e.retry_after_ms = Some(u32::try_from(secondes.saturating_mul(1000)).unwrap_or(u32::MAX));
    e
}

/// Client du site : pas de redirection suivie (la session ne part nulle part ailleurs).
fn client_site(version: &str) -> Result<reqwest::Client, AppError> {
    // Même fournisseur de chiffrement que le client poe.ninja.
    let _ = crate::forge_prices::client(version)?;
    reqwest::Client::builder()
        .user_agent(crate::forge_prices::user_agent(
            version,
            "outil personnel ; lecture des coffres",
        ))
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| erreur(format!("Client HTTP indisponible ({e}).")))
}

async fn lire_onglet(
    state: &Poe1Stash,
    client: &reqwest::Client,
    sid: &str,
    compte: &str,
    ligue: &str,
    index: u32,
    avec_liste: bool,
) -> Result<Value, AppError> {
    let enc = crate::forge_prices::encode;
    let url = format!(
        "{SITE}?league={}&realm=pc&accountName={}&tabs={}&tabIndex={index}",
        enc(ligue),
        enc(compte),
        u8::from(avec_liste)
    );
    if let Some(s) = state.pause_restante() {
        return Err(limite(s));
    }
    let permis = tokio::time::timeout(
        ATTENTE_MAX,
        state.budget.acquire("stash", Priority::Interactive),
    )
    .await
    .map_err(|_| limite(ATTENTE_MAX.as_secs()))?;
    let resp = match client
        .get(&url)
        .header("Cookie", format!("POESESSID={sid}"))
        .send()
        .await
    {
        Ok(r) => r,
        Err(e) => {
            drop(permis);
            return Err(app_error(
                ErrorCode::Network,
                format!("pathofexile.com injoignable ({e})."),
            ));
        }
    };
    let code = resp.status().as_u16();
    let paires: Vec<(String, String)> = resp
        .headers()
        .iter()
        .filter_map(|(k, v)| Some((k.as_str().to_string(), v.to_str().ok()?.to_string())))
        .collect();
    let politique = parse_policy_from_pairs(paires.iter().map(|(k, v)| (k.as_str(), v.as_str())))
        .ok()
        .flatten();
    permis.complete(politique.as_ref(), code);
    match code {
        200 => {}
        429 => {
            let attente = paires
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case("retry-after"))
                .and_then(|(_, v)| v.trim().parse::<u64>().ok())
                .map_or(PAUSE_REFUS, Duration::from_secs);
            state.pause_pour(attente);
            return Err(limite(attente.as_secs()));
        }
        301..=303 | 307 | 308 | 401 | 403 => {
            return Err(erreur(
                "pathofexile.com refuse la lecture : vérifie le nom de compte (avec son #1234) et la ligue, \
                 ou reconnecte-toi sur le site et recopie une nouvelle valeur de POESESSID.",
            ));
        }
        404 => {
            return Err(erreur(format!(
                "Ligue « {ligue} » ou onglet {index} introuvable."
            )));
        }
        _ => {
            return Err(app_error(
                ErrorCode::Network,
                format!("pathofexile.com a répondu {code}."),
            ));
        }
    }
    let texte = resp
        .text()
        .await
        .map_err(|e| app_error(ErrorCode::Network, format!("Réponse illisible ({e}).")))?;
    let doc: Value = serde_json::from_str(&texte).map_err(|_| {
        erreur("Réponse inattendue de pathofexile.com (pas des données de coffre).")
    })?;
    if let Some(m) = doc["error"]["message"].as_str() {
        return Err(erreur(format!("pathofexile.com : {m}")));
    }
    Ok(doc)
}

fn identifiants(app: &AppHandle) -> Result<(String, String, String), AppError> {
    let s = app.state::<SettingsStore>().get();
    let compte = s
        .poe1
        .account
        .clone()
        .filter(|c| !c.trim().is_empty())
        .ok_or_else(|| erreur("Indique d'abord ton nom de compte pathofexile.com."))?;
    let sid = crate::secret::lire()
        .ok_or_else(|| erreur("Indique d'abord ta session pathofexile.com (POESESSID)."))?;
    Ok((compte, sid, s.league_for(Game::Poe1).to_string()))
}

/// Enregistre le compte (et la session si elle est donnée), puis vérifie l'accès
/// en lisant la liste des onglets.
pub async fn connecter(
    app: &AppHandle,
    compte: String,
    sid: Option<String>,
) -> Result<Vec<Onglet>, AppError> {
    let compte = compte.trim().to_string();
    if compte.is_empty() || !compte.contains('#') {
        return Err(erreur(
            "Nom de compte attendu au format « Nom#1234 » (visible sur ta page de compte).",
        ));
    }
    if let Some(sid) = sid.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        if !crate::secret::valide(sid) {
            return Err(erreur(
                "Ce n'est pas une valeur de POESESSID (32 caractères, chiffres et lettres a à f).",
            ));
        }
        crate::secret::ecrire(sid).map_err(erreur)?;
    }
    app.state::<SettingsStore>()
        .update(app, |s| s.poe1.account = Some(compte))
        .map_err(|e| erreur(format!("Réglage non enregistré ({e}).")))?;
    onglets(app).await
}

/// Oublie la session (le nom de compte et les relevés restent).
pub fn oublier(app: &AppHandle) {
    crate::secret::effacer();
    let _ = app.emit(EVENT_CHANGED, status(app));
}

/// Liste des onglets du compte, dans la ligue PoE 1 choisie (une requête).
pub async fn onglets(app: &AppHandle) -> Result<Vec<Onglet>, AppError> {
    let (compte, sid, ligue) = identifiants(app)?;
    let client = client_site(&app.package_info().version.to_string())?;
    let doc = lire_onglet(
        &app.state::<Poe1Stash>(),
        &client,
        &sid,
        &compte,
        &ligue,
        0,
        true,
    )
    .await?;
    Ok(coffre::onglets(&doc))
}

/// Onglets suivis (au plus [`MAX_ONGLETS`]).
pub fn choisir(app: &AppHandle, mut index: Vec<u32>) -> Result<StashStatus, AppError> {
    index.sort_unstable();
    index.dedup();
    if index.len() > MAX_ONGLETS {
        return Err(erreur(format!(
            "Choisis au plus {MAX_ONGLETS} onglets : chaque onglet est une lecture sur le site."
        )));
    }
    app.state::<SettingsStore>()
        .update(app, |s| s.poe1.stash_tabs = index)
        .map_err(|e| erreur(format!("Réglage non enregistré ({e}).")))?;
    Ok(status(app))
}

struct Libere<'a>(&'a AtomicBool);

impl Drop for Libere<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Relaxed);
    }
}

/// Relève les onglets suivis et leur valeur, et garde le relevé précédent.
pub async fn relever(app: &AppHandle) -> Result<StashStatus, AppError> {
    let (compte, sid, ligue) = identifiants(app)?;
    let tabs = app.state::<SettingsStore>().get().poe1.stash_tabs;
    if tabs.is_empty() {
        return Err(erreur("Choisis d'abord les onglets à suivre."));
    }
    let state = app.state::<Poe1Stash>();
    if state.occupe.swap(true, Ordering::Relaxed) {
        return Err(erreur("Un relevé est déjà en cours."));
    }
    let _libere = Libere(&state.occupe);
    let _ = app.emit(EVENT_CHANGED, status(app));

    let version = app.package_info().version.to_string();
    let client = client_site(&version)?;
    // La liste des onglets vient avec le premier onglet lu (noms à jour).
    let mut lus: Vec<(Onglet, Vec<coffre::ObjetCoffre>)> = Vec::new();
    let mut noms: Vec<Onglet> = Vec::new();
    for (n, &index) in tabs.iter().enumerate() {
        if n > 0 {
            tokio::time::sleep(PAUSE).await;
        }
        let doc = lire_onglet(&state, &client, &sid, &compte, &ligue, index, n == 0).await?;
        if n == 0 {
            noms = coffre::onglets(&doc);
        }
        let onglet = noms
            .iter()
            .find(|o| o.index == index)
            .cloned()
            .unwrap_or(Onglet {
                index,
                nom: format!("Onglet {index}"),
                genre: String::new(),
            });
        lus.push((onglet, coffre::objets(&doc)));
    }

    // Pages poe.ninja nécessaires (gardées 30 min par l'overlay de PoE 1).
    let ninja_client = crate::forge_prices::client(&version)?;
    let cache = app.state::<crate::poe1_items::Poe1Ninja>();
    let mut pages = std::collections::HashMap::new();
    let devises = ninja::Page::Echange("Currency");
    let mut a_lire = coffre::pages_necessaires(lus.iter().flat_map(|(_, o)| o));
    if !a_lire.contains(&devises) {
        a_lire.insert(0, devises);
    }
    for p in a_lire {
        match cache.page(&ninja_client, &ligue, p).await {
            Ok(doc) => {
                pages.insert(p, doc);
            }
            Err(e) => log::warn!("poe.ninja, page {} : {}", p.chemin(), e.message),
        }
    }
    let cours = pages.get(&devises).and_then(ninja::cours_divine);
    let releve = coffre::evaluer(
        crate::time::rfc3339_now(),
        ligue,
        &lus,
        &|p| pages.get(&p).cloned(),
        cours,
    );

    let (releve_ligue, releve_chaos) = (releve.ligue.clone(), releve.chaos);
    let f = {
        let mut g = state.releves.lock().unwrap_or_else(|e| e.into_inner());
        coffre::ajouter_historique(&mut g.historique, &releve);
        g.precedent = g.dernier.take();
        g.dernier = Some(releve);
        g.clone()
    };
    state.enregistrer(app, &f);
    // Un relevé réussi relance le relevé automatique arrêté.
    *state.auto_erreur.lock().unwrap_or_else(|e| e.into_inner()) = None;
    // Gain de la session Atlas Ledger en cours (bandeau, carte Ledger).
    crate::ledger::on_stash_snapshot(app, &releve_ligue, releve_chaos);
    drop(_libere);
    let s = status(app);
    let _ = app.emit(EVENT_CHANGED, &s);
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_refus_du_site_bloque_les_lectures_jusqu_au_retry_after() {
        let state = Poe1Stash::default();
        assert_eq!(state.pause_restante(), None);
        state.pause_pour(Duration::from_secs(90));
        let reste = state.pause_restante().expect("pause active");
        assert!((89..=90).contains(&reste));
        let e = limite(90);
        assert_eq!(e.retry_after_ms, Some(90_000));
        assert!(e.message.contains("90 secondes"));
        state.pause_pour(Duration::ZERO);
        assert_eq!(state.pause_restante(), None);
    }

    #[test]
    fn releve_automatique_du_apres_l_intervalle() {
        assert!(!auto_due(10, Duration::from_secs(599)));
        assert!(auto_due(10, Duration::from_secs(600)));
        assert!(!auto_due(0, Duration::from_secs(100_000)), "coupé");
    }
}
