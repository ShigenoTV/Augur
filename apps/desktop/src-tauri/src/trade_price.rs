//! Cote de l'équipement de PoE 2 (normal, magique, rare, unique) par le site de trade, sur le
//! raccourci du joueur (Alt+P par défaut).
//!
//! Décision de Max du 18/11/2026 : comme Awakened PoE Trade et Exiled
//! Exchange 2, la recherche part du PC du joueur, une fois par appui, et suit
//! les limites que GGG renvoie (`X-Rate-Limit-*`, via `augur-ratelimit`). Au
//! premier refus (429), Augur s'arrête et affiche le temps d'attente donné par
//! GGG. Une cote = une à trois recherches (stricte, puis élargie si aucune
//! annonce : voir `cote::etapes_trade`) et un `fetch` des
//! [`cote::ANNONCES_MAX`] annonces les moins chères.

use std::time::Duration;

use augur_ratelimit::{BudgetManager, LimiterConfig, Priority, parse_policy_from_pairs};
use poe2_core::cote;
use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Manager};

use crate::contracts::{AppError, ErrorCode, ParsedItem, PriceEstimate, PriceSource, app_error};
use crate::game::Game;

const API: &str = "https://www.pathofexile.com/api/trade2";
const API_POE1: &str = "https://www.pathofexile.com/api/trade";
const SITE: &str = "https://www.pathofexile.com/trade2/search/poe2";

/// Attente maximale d'un créneau libre : au-delà, on rend la main au joueur.
const ATTENTE_MAX: Duration = Duration::from_secs(8);

/// Budget des requêtes au site de trade, partagé par toute l'appli.
pub struct TradeBudget(BudgetManager);

impl Default for TradeBudget {
    fn default() -> Self {
        Self(BudgetManager::new(LimiterConfig::default()))
    }
}

/// Résultat d'une cote trade, pour l'overlay.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TradePriceCheck {
    /// Absent quand aucune annonce comparable n'est en ligne.
    pub price: Option<PriceEstimate>,
    /// Annonces en ligne trouvées par la recherche.
    pub total: u32,
    /// Adresse des résultats sur le site de trade (« voir les annonces »).
    pub url: String,
    /// Mods que le site de trade ne sait pas chercher (recherche plus large).
    pub ignored: Vec<String>,
    /// Recherche élargie faute d'annonce avec tous les mods (`None` : stricte).
    pub widened: Option<cote::Elargissement>,
    /// Mods exigés au moins sur le total cherché (recherche élargie).
    pub min_mods: u32,
    pub total_mods: u32,
    /// Mods de l'objet, cochés comme dans cette recherche : le joueur peut changer la sélection
    /// et relancer la cote.
    pub mods: Vec<cote::ModTrade>,
    /// Cote faite avec les mods choisis par le joueur.
    pub custom: bool,
    /// Recherche sur toutes les bases de la catégorie (choix du joueur).
    pub any_base: bool,
    /// Base de l'objet, si le joueur peut choisir « toutes les bases » à la place.
    pub base: Option<String>,
    /// Annonces lues (les moins chères), détaillées dans la cote seule.
    pub listings: Vec<cote::AnnonceTrade>,
    /// Annonces de plus de 24 h écartées du prix.
    pub stale_excluded: u32,
    /// Prix conseillé pour vendre vite, dans la devise de `price`.
    pub sell_fast: Option<f64>,
    /// Recherches trade encore permises par GGG dans la fenêtre la plus serrée, et sa durée (s).
    pub searches_left: Option<u32>,
    pub searches_window_s: Option<u32>,
}

/// Recherches encore permises sur un point d'accès : la fenêtre GGG la plus serrée
/// (restant, durée en s). `None` tant que GGG n'a pas donné ses limites.
fn restant(budget: &BudgetManager, point: &str) -> Option<(u32, u32)> {
    budget
        .view_for(point)
        .filter(|v| v.known)?
        .windows
        .iter()
        .map(|w| (w.usable_hits.saturating_sub(w.hits), w.period_s))
        .min_by_key(|(r, _)| *r)
}

fn erreur(code: ErrorCode, message: impl Into<String>) -> AppError {
    app_error(code, message.into())
}

/// Client du site de trade, partagé : la recherche et le `fetch` d'une cote, puis les cotes
/// suivantes, réutilisent la même connexion à pathofexile.com.
fn client(version: &str) -> Result<reqwest::Client, AppError> {
    static CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    crate::forge_prices::partage(&CLIENT, || {
        crate::forge_prices::installer_chiffrement();
        reqwest::Client::builder()
            .user_agent(crate::forge_prices::user_agent(
                version,
                "outil personnel PoE 2 ; cote à la demande du joueur",
            ))
            .timeout(Duration::from_secs(15))
            .build()
            .map_err(|e| {
                erreur(
                    ErrorCode::Network,
                    format!("Client HTTP indisponible ({e})."),
                )
            })
    })
}

/// Envoie une requête au site de trade sous le contrôle du budget.
async fn envoyer(
    budget: &BudgetManager,
    point: &str,
    requete: reqwest::RequestBuilder,
) -> Result<Value, AppError> {
    let permis = tokio::time::timeout(ATTENTE_MAX, budget.acquire(point, Priority::Interactive))
        .await
        .map_err(|_| {
            erreur(
                ErrorCode::RateLimited,
                "Limite du site de trade : réessaie dans quelques secondes.",
            )
        })?;
    let resp = match requete.send().await {
        Ok(r) => r,
        Err(e) => {
            drop(permis);
            return Err(erreur(
                ErrorCode::Network,
                format!("Site de trade injoignable ({e})."),
            ));
        }
    };
    let status = resp.status().as_u16();
    let paires: Vec<(String, String)> = resp
        .headers()
        .iter()
        .filter_map(|(k, v)| Some((k.as_str().to_string(), v.to_str().ok()?.to_string())))
        .collect();
    let politique = parse_policy_from_pairs(paires.iter().map(|(k, v)| (k.as_str(), v.as_str())))
        .ok()
        .flatten();
    permis.complete(politique.as_ref(), status);
    match status {
        200 => {}
        429 => {
            let secondes = paires
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case("retry-after"))
                .and_then(|(_, v)| v.trim().parse::<u32>().ok())
                .unwrap_or(60);
            let mut e = erreur(
                ErrorCode::RateLimited,
                format!("Le site de trade demande une pause : réessaie dans {secondes} s."),
            );
            e.retry_after_ms = Some(secondes.saturating_mul(1000));
            return Err(e);
        }
        400 => {
            return Err(erreur(
                ErrorCode::Unsupported,
                "Le site de trade n'a pas compris la recherche de cet objet.",
            ));
        }
        401 | 403 => {
            return Err(erreur(
                ErrorCode::Network,
                format!("Le site de trade a refusé la requête ({status})."),
            ));
        }
        _ => {
            return Err(erreur(
                ErrorCode::Network,
                format!("Le site de trade a répondu {status}."),
            ));
        }
    }
    let texte = resp
        .text()
        .await
        .map_err(|e| erreur(ErrorCode::Network, format!("Réponse illisible ({e}).")))?;
    serde_json::from_str(&texte)
        .map_err(|_| erreur(ErrorCode::Network, "Réponse inattendue du site de trade."))
}

/// Cote trade de l'objet (ligue PoE 2 des Réglages). `choix` : mods choisis par le joueur dans
/// l'overlay (une seule recherche, sans élargissement) ; `None` : la cote automatique.
pub async fn coter(
    app: &AppHandle,
    item: &ParsedItem,
    choix: Option<Vec<cote::ChoixMod>>,
    toutes_bases: bool,
    edition: Option<poe2_core::edition::Edition>,
) -> Result<TradePriceCheck, AppError> {
    // Éditeur de la cote : l'objet tel qu'il serait avec les runes et la qualité choisies.
    let edition = edition.unwrap_or_default();
    let objet = poe2_core::edition::objet_edite(&item.raw_text, &edition)
        .map_err(|e| erreur(ErrorCode::ParseFailed, e.to_string()))?;
    let reglages = app.state::<crate::settings::SettingsStore>().get();
    let part = reglages.price_check.part();
    let recherche = match &choix {
        Some(c) => cote::recherche_choisie(&objet, c, toutes_bases),
        None => cote::recherche_trade_avec(&objet, part),
    };
    let recherche = recherche.ok_or_else(|| {
        erreur(
            ErrorCode::Unsupported,
            "Le site de trade ne sait pas comparer cet objet (équipement seulement).",
        )
    })?;
    let ligue = reglages
        .price_check
        .league(reglages.league_for(Game::Poe2))
        .to_string();
    // Cours des devises (échange officiel / poe.ninja, pas le site de trade) chargés pendant
    // la recherche plutôt qu'après le `fetch` : au premier appui de l'heure, ils ne s'ajoutent
    // plus au temps de la cote. Aucune requête de plus : la cote les lisait déjà.
    let devises = {
        let app = app.clone();
        tauri::async_runtime::spawn(async move { crate::poe2_price::page_devises(&app).await })
    };
    let version = app.package_info().version.to_string();
    let http = client(&version)?;
    let budget = &app.state::<TradeBudget>().0;
    let enc = crate::forge_prices::encode;

    // Recherche stricte, puis élargie tant qu'aucune annonce ne correspond
    // (1 à 2 recherches de plus, sous le même budget). Mods choisis par le
    // joueur : sa recherche d'abord, élargie de la même façon si elle ne trouve rien.
    let mut etapes = if choix.is_some() {
        cote::etapes_relance(&objet, &recherche)
    } else {
        cote::etapes_trade(&objet, &recherche)
    };
    // Vendeurs choisis dans Réglages : Instant Buyout, en personne, ou les deux.
    let statut = reglages.price_check.sellers.status();
    for e in &mut etapes {
        e.requete["query"]["status"]["option"] = statut.into();
    }
    let mut i = 0;
    let (recu, etape) = loop {
        let e = &etapes[i];
        let recu = envoyer(
            budget,
            "trade2-search",
            http.post(format!("{API}/search/poe2/{}", enc(&ligue)))
                .header("Content-Type", "application/json")
                .body(e.requete.to_string()),
        )
        .await?;
        i += 1;
        if recu["total"].as_u64().unwrap_or(0) > 0 || i == etapes.len() {
            break (recu, e);
        }
    };
    let id = recu["id"]
        .as_str()
        .ok_or_else(|| erreur(ErrorCode::Network, "Réponse de recherche sans identifiant."))?
        .to_string();
    let url = format!("{SITE}/{}/{}", enc(&ligue), enc(&id));
    let total = recu["total"].as_u64().unwrap_or(0).min(u64::from(u32::MAX)) as u32;
    let annonces: Vec<&str> = recu["result"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .take(cote::ANNONCES_MAX)
        .collect();
    let mut check = TradePriceCheck {
        price: None,
        total,
        url,
        ignored: recherche.ignorees.clone(),
        widened: etape.elargissement,
        min_mods: etape.mods_min as u32,
        total_mods: etape.mods_total as u32,
        mods: match &choix {
            Some(c) => cote::mods_choisis(&objet, c),
            None => cote::mods_trade_avec(&objet, part),
        },
        custom: choix.is_some(),
        any_base: choix.is_some() && toutes_bases && cote::categorie_trade(&objet).is_some(),
        base: cote::categorie_trade(&objet)
            .filter(|_| !recherche.base_nom.is_empty())
            .map(|_| recherche.base_nom.clone()),
        listings: Vec::new(),
        stale_excluded: 0,
        sell_fast: None,
        searches_left: None,
        searches_window_s: None,
    };
    if let Some((r, p)) = restant(budget, "trade2-search") {
        check.searches_left = Some(r);
        check.searches_window_s = Some(p);
    }
    if annonces.is_empty() {
        return Ok(check);
    }
    let lues = envoyer(
        budget,
        "trade2-fetch",
        http.get(format!(
            "{API}/fetch/{}?query={}&realm=poe2",
            annonces.join(","),
            enc(&id)
        )),
    )
    .await?;

    // Cours des devises, lancés au début de la cote (gardés en mémoire ensuite).
    let devises = devises
        .await
        .map_err(|e| erreur(ErrorCode::Internal, format!("Cours des devises ({e}).")))??;
    let taux = cote::taux_devises(&devises);
    // Annonces de plus de 24 h écartées du prix s'il en reste au moins 3 récentes.
    let depuis = crate::time::rfc3339_from_unix(crate::time::unix_now() - 86_400);
    check.listings = cote::annonces_detail(
        &lues,
        &taux,
        reglages.price_check.account(),
        statut,
        Some(&depuis),
    );
    let (prix, ecartees) = cote::prix_retenus(&check.listings);
    check.stale_excluded = ecartees as u32;
    let divine = taux.get("divine").copied();
    let chaos = taux
        .get("chaos")
        .copied()
        .filter(|_| reglages.price_check.currency == crate::settings::PriceCurrency::Chaos);
    let conversion = |mediane: f64| match (divine, chaos) {
        (Some(d), _) if mediane >= d => ("divine", d),
        (_, Some(c)) => ("chaos", c),
        _ => ("exalted", 1.0),
    };
    // Pile de monnaie (secours trade) : les annonces donnent le prix d'une unité, la cote vaut la
    // pile, comme celle du marché.
    let pile = objet
        .taille_pile
        .map(|(n, _)| n)
        .filter(|n| *n > 1 && objet.rarete == poe2_core::parser::Rarete::Devise);
    let n = f64::from(pile.unwrap_or(1));
    check.sell_fast = cote::fourchette(&prix).and_then(|(_, mediane, _)| {
        let (_, t) = conversion(mediane * n);
        cote::prix_vente_rapide(&prix).map(|v| cote::arrondi(v * n / t))
    });
    check.price = cote::fourchette(&prix).map(|(bas, mediane, haut)| {
        let (devise, t) = conversion(mediane * n);
        PriceEstimate {
            currency: devise.into(),
            low: cote::arrondi(bas * n / t),
            median: cote::arrondi(mediane * n / t),
            high: cote::arrondi(haut * n / t),
            sample_size: prix.len() as u32,
            source: PriceSource::Trade,
            league: ligue.clone(),
            observed_at: crate::time::rfc3339_now(),
            stale: false,
            quantity: pile,
            unit_price: pile.map(|_| cote::arrondi(mediane / t)),
            trend: None,
        }
    });
    Ok(check)
}

/// Annonces lues par emplacement pour la répartition d'un budget (idée n°7, lot 2).
pub const ANNONCES_ACHAT: usize = 10;

/// Objets en vente (PoE 2) qui améliorent la pièce de classe `classe`, au plus `budget` Exalted :
/// la recherche d'upgrades pondérée (Alt+U) triée par prix croissant, puis un `fetch` des
/// [`ANNONCES_ACHAT`] moins chers. Deux requêtes, sur l'appui du joueur, aux limites GGG (arrêt
/// au premier refus). `taux` : cours des devises en Exalted, lus une fois par l'appelant.
pub async fn objets_en_vente(
    app: &AppHandle,
    build: &poe2_core::pob::BuildPob,
    classe: &str,
    budget_ex: f64,
    taux: &std::collections::BTreeMap<String, f64>,
) -> Result<Vec<cote::ObjetAnnonce>, AppError> {
    let r = poe2_core::comparaison::recherche::recherche(build, classe)
        .map_err(|e| erreur(ErrorCode::Unsupported, e.to_string()))?;
    if r.poids.is_empty() {
        return Ok(Vec::new());
    }
    let max = budget_ex.ceil().clamp(1.0, f64::from(u32::MAX)) as u32;
    let mut requete = crate::upgrade_search::requete(&r, Some((max, "exalted")));
    requete["sort"] = serde_json::json!({ "price": "asc" });
    let reglages = app.state::<crate::settings::SettingsStore>().get();
    let statut = reglages.price_check.sellers.status();
    requete["query"]["status"]["option"] = statut.into();
    let ligue = reglages
        .price_check
        .league(reglages.league_for(Game::Poe2))
        .to_string();
    lire_en_vente(app, Game::Poe2, &ligue, &requete, taux).await
}

/// Une recherche (`requete` : `query` + `sort`) du site de trade de `jeu` puis un `fetch` des
/// [`ANNONCES_ACHAT`] premières annonces, aux limites GGG.
pub async fn lire_en_vente(
    app: &AppHandle,
    jeu: Game,
    ligue: &str,
    requete: &Value,
    taux: &std::collections::BTreeMap<String, f64>,
) -> Result<Vec<cote::ObjetAnnonce>, AppError> {
    let reglages = app.state::<crate::settings::SettingsStore>().get();
    let statut = requete["query"]["status"]["option"]
        .as_str()
        .unwrap_or("online")
        .to_string();
    let (api, chemin, realm, point) = match jeu {
        Game::Poe2 => (API, "poe2/", "&realm=poe2", "trade2"),
        Game::Poe1 => (API_POE1, "", "", "trade1"),
    };
    let version = app.package_info().version.to_string();
    let http = client(&version)?;
    let budget = &app.state::<TradeBudget>().0;
    let enc = crate::forge_prices::encode;
    let recu = envoyer(
        budget,
        &format!("{point}-search"),
        http.post(format!("{api}/search/{chemin}{}", enc(ligue)))
            .header("Content-Type", "application/json")
            .body(requete.to_string()),
    )
    .await?;
    let Some(id) = recu["id"].as_str() else {
        return Ok(Vec::new());
    };
    let annonces: Vec<&str> = recu["result"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .take(ANNONCES_ACHAT)
        .collect();
    if annonces.is_empty() {
        return Ok(Vec::new());
    }
    let lues = envoyer(
        budget,
        &format!("{point}-fetch"),
        http.get(format!(
            "{api}/fetch/{}?query={}{realm}",
            annonces.join(","),
            enc(id)
        )),
    )
    .await?;
    Ok(cote::objets_annonces(
        &lues,
        taux,
        reglages.price_check.account(),
        &statut,
    ))
}

/// Objets en vente (PoE 1) qui améliorent la pièce `slot` selon PoB embarqué (recherche pondérée
/// de « Ou acheter »), au plus `budget_chaos`, les moins chers d'abord. `taux` : cours en Chaos.
pub async fn objets_en_vente_poe1(
    app: &AppHandle,
    slot: &str,
    budget_chaos: f64,
    taux: &std::collections::BTreeMap<String, f64>,
) -> Result<Vec<cote::ObjetAnnonce>, AppError> {
    let max = budget_chaos.ceil().clamp(1.0, f64::from(u32::MAX)) as u32;
    let Some(mut requete) = crate::poe1_calc::requete_upgrade(app, slot, max)? else {
        return Ok(Vec::new());
    };
    requete["sort"] = serde_json::json!({ "price": "asc" });
    let reglages = app.state::<crate::settings::SettingsStore>().get();
    requete["query"]["status"]["option"] = reglages.price_check.sellers.status().into();
    let ligue = reglages.league_for(Game::Poe1).to_string();
    lire_en_vente(app, Game::Poe1, &ligue, &requete, taux).await
}

/// Cours des devises de PoE 2 en Exalted (échange officiel / poe.ninja), pour chiffrer les achats.
pub async fn taux_poe2(
    app: &AppHandle,
) -> Result<std::collections::BTreeMap<String, f64>, AppError> {
    let page = crate::poe2_price::page_devises(app).await?;
    Ok(cote::taux_devises(&page))
}

/// Message au vendeur tel que le site de trade le donne : « @Nom … », une ligne, court.
pub fn message_vendeur_valide(text: &str) -> bool {
    text.starts_with('@') && text.chars().count() <= 400 && !text.chars().any(|c| c.is_control())
}

/// Ouvre les résultats d'une cote dans le navigateur (adresse du site de trade seulement).
pub fn ouvrir(url: &str) -> Result<(), AppError> {
    if !url.starts_with(SITE) {
        return Err(erreur(ErrorCode::Internal, "Adresse refusée."));
    }
    crate::upgrade_search::ouvrir(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn message_vendeur_seulement() {
        assert!(message_vendeur_valide(
            "@Vendeur#1 Hi, I would like to buy your Storm Thirst listed for 12 exalted"
        ));
        assert!(!message_vendeur_valide("/kick Vendeur"));
        assert!(!message_vendeur_valide("@a\n/exit"));
        assert!(!message_vendeur_valide(&format!("@{}", "x".repeat(400))));
    }
}
