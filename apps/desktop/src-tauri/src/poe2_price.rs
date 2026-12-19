//! Prix estimé d'un objet empilable de PoE 2 dans l'overlay (Alt+D).
//!
//! Seuls les objets empilables sont cotés ici (monnaies, essences, Omens, runes,
//! gemmes brutes…) ; les uniques et les rares passent par `trade_price`.
//! Source principale : l'échange de devises officiel de GGG (`poe2_exchange`,
//! décision de Max du 04/12/2026). Secours : poe.ninja, si l'échange ne répond
//! pas ou ne connaît pas l'objet. Une page poe.ninja est téléchargée à la
//! demande et gardée 30 minutes ; elle sert aussi à écarter un cours officiel à
//! plus de ×2 du sien (décision de Max du 07/12/2026).

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use poe2_core::cote;
use poe2_core::echange;
use poe2_core::forge::ninja::API;
use poe2_core::parser::{self, Objet};
use serde_json::Value;
use tauri::{AppHandle, Manager};

use crate::contracts::{AppError, ErrorCode, ParsedItem, PriceEstimate, PriceSource, app_error};
use crate::game::Game;

/// Durée de vie d'une page poe.ninja en mémoire.
const DUREE_CACHE: Duration = Duration::from_secs(30 * 60);

/// Une page téléchargée : moment du relevé (pour l'âge affiché) et contenu.
type Page = (Instant, String, Value);

#[derive(Default)]
pub struct Poe2Ninja {
    pages: Mutex<HashMap<(String, &'static str), Page>>,
}

impl Poe2Ninja {
    fn en_cache(&self, ligue: &str, categorie: &'static str) -> Option<(String, Value)> {
        let pages = self.pages.lock().unwrap_or_else(|e| e.into_inner());
        pages
            .get(&(ligue.to_string(), categorie))
            .filter(|(at, _, _)| at.elapsed() < DUREE_CACHE)
            .map(|(_, date, v)| (date.clone(), v.clone()))
    }

    /// Oublie la page d'une catégorie : la prochaine demande la retélécharge (bouton
    /// « actualiser » de la calculatrice).
    pub fn oublier(&self, ligue: &str, categorie: &'static str) {
        let mut pages = self.pages.lock().unwrap_or_else(|e| e.into_inner());
        pages.remove(&(ligue.to_string(), categorie));
    }

    /// Page d'échange d'une catégorie, avec la date de son relevé (RFC 3339).
    async fn page(
        &self,
        client: &reqwest::Client,
        ligue: &str,
        categorie: &'static str,
    ) -> Result<(String, Value), AppError> {
        if let Some(p) = self.en_cache(ligue, categorie) {
            return Ok(p);
        }
        let url = format!(
            "{API}/exchange/current/overview?league={}&type={categorie}",
            crate::forge_prices::encode(ligue)
        );
        let doc = crate::forge_prices::get_json(client, &url).await?;
        let date = crate::time::rfc3339_now();
        let mut pages = self.pages.lock().unwrap_or_else(|e| e.into_inner());
        pages.retain(|_, (at, _, _)| at.elapsed() < DUREE_CACHE);
        pages.insert(
            (ligue.to_string(), categorie),
            (Instant::now(), date.clone(), doc.clone()),
        );
        Ok((date, doc))
    }
}

/// Page des monnaies de la ligue PoE 2 (cours des devises du trade), au format poe.ninja :
/// échange de devises officiel, sinon poe.ninja.
pub async fn page_devises(app: &AppHandle) -> Result<Value, AppError> {
    let ligue = app
        .state::<crate::settings::SettingsStore>()
        .get()
        .league_for(Game::Poe2)
        .to_string();
    let client = crate::forge_prices::client(&app.package_info().version.to_string())?;
    // poe.ninja et l'échange officiel en même temps (deux sites différents, chacun sa limite).
    let ninja = {
        let (app, ligue) = (app.clone(), ligue.clone());
        tauri::async_runtime::spawn(async move {
            app.state::<Poe2Ninja>()
                .page(&client, &ligue, "Currency")
                .await
                .map(|(_, doc)| doc)
        })
    };
    let cours = crate::poe2_exchange::cours(app, Some(&ligue)).await;
    let ninja = ninja
        .await
        .map_err(|e| app_error(ErrorCode::Internal, format!("Cours poe.ninja ({e}).")))
        .and_then(|r| r);
    if let Ok((_, mut c)) = cours {
        if let Ok(doc) = &ninja {
            echange::corriger_ecarts(&mut c.prix, std::slice::from_ref(doc));
        }
        let page = echange::page(&c.prix, Some("Currency"));
        if cote::exalts_par_divine(&page).is_some() {
            return Ok(page);
        }
    }
    ninja
}

/// Prix en Exalted, ou en Divine dès qu'il atteint une Divine.
fn estimation(c: &cote::Cote, divine: Option<f64>, ligue: &str, date: String) -> PriceEstimate {
    let (devise, taux) = match divine {
        Some(d) if c.total >= d => ("divine", d),
        _ => ("exalted", 1.0),
    };
    let total = cote::arrondi(c.total / taux);
    let pile = c.quantite > 1;
    PriceEstimate {
        currency: devise.into(),
        low: total,
        median: total,
        high: total,
        sample_size: 0,
        source: PriceSource::CurrencyExchange,
        league: ligue.to_string(),
        observed_at: date,
        stale: false,
        quantity: pile.then_some(c.quantite),
        unit_price: pile.then(|| cote::arrondi(c.unite / taux)),
        trend: None,
    }
}

fn tendance(doc: &Value, objet: &Objet) -> Option<crate::contracts::PriceTrend> {
    cote::tendance(doc, objet).map(|(change, points)| crate::contracts::PriceTrend {
        change: cote::arrondi(change),
        points,
    })
}

fn non_cote(message: impl Into<String>) -> AppError {
    app_error(ErrorCode::Unsupported, message.into())
}

/// Cote de l'objet copié (ligue PoE 2 des Réglages) : échange de devises officiel, sinon
/// poe.ninja.
pub async fn estimer(app: &AppHandle, item: &ParsedItem) -> Result<PriceEstimate, AppError> {
    let objet: Objet = parser::parser(&item.raw_text)
        .map_err(|e| app_error(ErrorCode::ParseFailed, e.to_string()))?;
    let pages = cote::pages(&objet);
    if pages.is_empty() {
        return Err(non_cote(
            "Pas de cote automatique pour ce genre d'objet : compare sur le site de trade.",
        ));
    }
    let ligue = app
        .state::<crate::settings::SettingsStore>()
        .get()
        .league_for(Game::Poe2)
        .to_string();
    let client = crate::forge_prices::client(&app.package_info().version.to_string())?;
    let ninja = app.state::<Poe2Ninja>();
    if let Ok((_, mut c)) = crate::poe2_exchange::cours(app, Some(&ligue)).await {
        // Catégorie de l'objet dans les cours officiels : sa page poe.ninja (et celle des
        // devises, pour la Divine) sert à écarter un cours faussé, à plus de ×2 (décision de
        // Max du 07/12/2026).
        if let Some(categorie) = pages
            .iter()
            .copied()
            .find(|cat| cote::coter(&echange::page(&c.prix, Some(cat)), &objet).is_some())
        {
            let mut docs = Vec::new();
            for cat in [categorie, "Currency"] {
                if let Ok((_, doc)) = ninja.page(&client, &ligue, cat).await {
                    docs.push(doc);
                }
                if categorie == "Currency" {
                    break;
                }
            }
            echange::corriger_ecarts(&mut c.prix, &docs);
        }
        let page = echange::page(&c.prix, None);
        if let Some(cote) = cote::coter(&page, &objet) {
            let divine = c.prix.get(echange::DIVINE).copied();
            let date = crate::time::rfc3339_from_unix(i64::try_from(c.jusqua).unwrap_or(0));
            let mut e = estimation(&cote, divine, &ligue, date);
            // Tendance sur 7 jours : courbe de poe.ninja (l'échange officiel n'en donne pas).
            for cat in pages.iter().copied() {
                if let Ok((_, doc)) = ninja.page(&client, &ligue, cat).await
                    && let Some(t) = tendance(&doc, &objet)
                {
                    e.trend = Some(t);
                    break;
                }
            }
            return Ok(e);
        }
    }
    for categorie in pages {
        let (date, doc) = ninja.page(&client, &ligue, categorie).await?;
        let Some(c) = cote::coter(&doc, &objet) else {
            continue;
        };
        // Cours de la Divine : page des devises (souvent déjà en mémoire).
        let divine = match categorie {
            "Currency" => cote::exalts_par_divine(&doc),
            _ => ninja
                .page(&client, &ligue, "Currency")
                .await
                .ok()
                .and_then(|(_, d)| cote::exalts_par_divine(&d)),
        };
        let mut e = estimation(&c, divine, &ligue, date);
        e.trend = tendance(&doc, &objet);
        return Ok(e);
    }
    Err(non_cote(format!("Pas de cote pour cet objet en {ligue}.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(unite: f64, quantite: u32) -> cote::Cote {
        cote::Cote {
            unite,
            quantite,
            total: unite * f64::from(quantite),
        }
    }

    #[test]
    fn passe_en_divine_au_dela_d_une_divine() {
        let p = estimation(
            &c(47.5, 20),
            Some(500.0),
            "Rise",
            "2026-11-18T19:00:00Z".into(),
        );
        assert_eq!((p.currency.as_str(), p.median), ("divine", 1.9));
        assert_eq!((p.quantity, p.unit_price), (Some(20), Some(0.095)));
        let p = estimation(&c(2.0, 1), Some(500.0), "Rise", String::new());
        assert_eq!((p.currency.as_str(), p.median), ("exalted", 2.0));
        assert_eq!((p.quantity, p.unit_price), (None, None));
        // Cours inconnu : on reste en Exalted.
        assert_eq!(
            estimation(&c(900.0, 1), None, "Rise", String::new()).currency,
            "exalted"
        );
    }
}
