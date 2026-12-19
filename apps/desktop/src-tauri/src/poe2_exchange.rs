//! Cours des devises de PoE 2 depuis l'échange de devises officiel de GGG (décision de Max du
//! 04/12/2026), poe.ninja restant le secours (voir `poe2_price` et `forge_prices`).
//!
//! L'API publique (`poe2_core::echange::API`) sert un digest par heure terminée. Augur cumule les
//! [`echange::HEURES`] dernières heures de la ligue des Réglages. Chaque heure est téléchargée une
//! seule fois (un digest passé ne change plus) et gardée en mémoire, réduite à la ligue : au plus
//! une requête par heure en usage normal. Les limites de GGG sont suivies (`X-Rate-Limit-*` via
//! `augur-ratelimit`) et Augur s'arrête au premier refus (429, 403 ou erreur serveur) : plus aucune
//! requête pendant le délai donné par GGG (10 minutes par défaut), les prix passent par poe.ninja.

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use augur_ratelimit::{BudgetManager, LimiterConfig, Priority, parse_policy_from_pairs};
use poe2_core::echange::{self, Digest};
use tauri::{AppHandle, Manager};

use crate::contracts::{AppError, ErrorCode, app_error};
use crate::game::Game;

/// Attente maximale d'un créneau libre avant de passer au secours.
const ATTENTE_MAX: Duration = Duration::from_secs(5);
/// Pause après un refus sans `Retry-After`.
const PAUSE_REFUS: Duration = Duration::from_secs(600);
/// Après une erreur réseau, pas de nouvel essai avant 2 minutes (le secours prend le relais).
const PAUSE_RESEAU: Duration = Duration::from_secs(120);
/// Marge après la fin d'une heure avant de la demander : une heure demandée trop tôt répond 404,
/// et ce 404 peut rester en cache chez le CDN de GGG.
const MARGE_PUBLICATION: u64 = 15 * 60;
/// Heures gardées en mémoire (par ligue).
const HEURES_GARDEES: u64 = 6;

/// Cours calculés d'une ligue : prix en Exalted par objet (`Metadata/...`) et fin de la dernière
/// heure comptée (unix).
#[derive(Clone, Debug, Default)]
pub struct Cours {
    pub prix: BTreeMap<String, f64>,
    pub jusqua: u64,
}

/// Ligue et heures d'un calcul de cours.
type CleCalcul = (String, Vec<u64>);

pub struct Poe2Exchange {
    budget: BudgetManager,
    /// (ligue, heure) -> digest réduit à la ligue (`None` : heure absente, 404).
    heures: Mutex<BTreeMap<(String, u64), Option<Digest>>>,
    /// Pas de requête avant cet instant (refus de GGG ou erreur réseau).
    pause: Mutex<Option<Instant>>,
    /// Derniers cours calculés : (ligue, heures demandées) -> cours.
    calcul: Mutex<Option<(CleCalcul, Cours)>>,
}

impl Default for Poe2Exchange {
    fn default() -> Self {
        Self {
            budget: BudgetManager::new(LimiterConfig::default()),
            heures: Mutex::default(),
            pause: Mutex::default(),
            calcul: Mutex::default(),
        }
    }
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default()
}

fn indisponible(message: impl Into<String>) -> AppError {
    app_error(ErrorCode::Network, message.into())
}

enum Reponse {
    Digest(Digest),
    Absente,
}

impl Poe2Exchange {
    fn en_pause(&self) -> bool {
        let p = self.pause.lock().unwrap_or_else(|e| e.into_inner());
        p.is_some_and(|t| Instant::now() < t)
    }

    fn pause_pour(&self, d: Duration) {
        *self.pause.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now() + d);
    }

    /// Télécharge le digest d'une heure. Un refus ou une erreur met les requêtes en pause.
    async fn telecharger(
        &self,
        client: &reqwest::Client,
        ligue: &str,
        heure: u64,
    ) -> Result<Reponse, AppError> {
        let permis = tokio::time::timeout(
            ATTENTE_MAX,
            self.budget
                .acquire("currency-exchange", Priority::Interactive),
        )
        .await
        .map_err(|_| indisponible("Limite de l'échange de devises atteinte."))?;
        let resp = match client.get(format!("{}/{heure}", echange::API)).send().await {
            Ok(r) => r,
            Err(e) => {
                drop(permis);
                self.pause_pour(PAUSE_RESEAU);
                return Err(indisponible(format!(
                    "Échange de devises injoignable ({e})."
                )));
            }
        };
        let status = resp.status().as_u16();
        let paires: Vec<(String, String)> = resp
            .headers()
            .iter()
            .filter_map(|(k, v)| Some((k.as_str().to_string(), v.to_str().ok()?.to_string())))
            .collect();
        let politique =
            parse_policy_from_pairs(paires.iter().map(|(k, v)| (k.as_str(), v.as_str())))
                .ok()
                .flatten();
        permis.complete(politique.as_ref(), status);
        match status {
            200 => {}
            404 => return Ok(Reponse::Absente),
            _ => {
                let attente = paires
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case("retry-after"))
                    .and_then(|(_, v)| v.trim().parse::<u64>().ok())
                    .map_or(PAUSE_REFUS, |s| Duration::from_secs(s.max(60)));
                self.pause_pour(attente);
                return Err(indisponible(format!(
                    "L'échange de devises a répondu {status}."
                )));
            }
        }
        let texte = resp.text().await.map_err(|e| {
            self.pause_pour(PAUSE_RESEAU);
            indisponible(format!("Réponse de l'échange illisible ({e})."))
        })?;
        let digest: Digest = serde_json::from_str(&texte).map_err(|e| {
            self.pause_pour(PAUSE_REFUS);
            indisponible(format!("Réponse de l'échange inattendue ({e})."))
        })?;
        Ok(Reponse::Digest(digest.ligue(ligue)))
    }

    /// Digest d'une heure : en mémoire, sinon téléchargé.
    async fn heure(
        &self,
        client: &reqwest::Client,
        ligue: &str,
        heure: u64,
    ) -> Result<Option<Digest>, AppError> {
        let cle = (ligue.to_string(), heure);
        if let Some(d) = self
            .heures
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&cle)
        {
            return Ok(d.clone());
        }
        if self.en_pause() {
            return Err(indisponible("Échange de devises en pause."));
        }
        let d = match self.telecharger(client, ligue, heure).await? {
            Reponse::Digest(d) => Some(d),
            Reponse::Absente => None,
        };
        let mut h = self.heures.lock().unwrap_or_else(|e| e.into_inner());
        let plus_vieille = heure.saturating_sub(HEURES_GARDEES * 3600);
        h.retain(|(_, t), _| *t >= plus_vieille);
        // Une heure absente est gardée aussi : la redemander ne la ferait pas paraître.
        h.insert(cle, d.clone());
        Ok(d)
    }

    /// Cours de la ligue sur les dernières heures publiées. `Err` : rien d'exploitable (le
    /// secours poe.ninja prend le relais).
    pub async fn cours(&self, client: &reqwest::Client, ligue: &str) -> Result<Cours, AppError> {
        let maintenant = now_unix().saturating_sub(MARGE_PUBLICATION);
        let mut heures = echange::heures(maintenant, echange::HEURES);
        // Dernière heure pas encore publiée : on décale d'une heure.
        if self.heure(client, ligue, heures[0]).await?.is_none() {
            heures = echange::heures(maintenant.saturating_sub(3600), echange::HEURES);
        }
        let cle = (ligue.to_string(), heures.clone());
        if let Some((k, c)) = &*self.calcul.lock().unwrap_or_else(|e| e.into_inner())
            && *k == cle
        {
            return Ok(c.clone());
        }
        let mut digests = Vec::new();
        for h in &heures {
            match self.heure(client, ligue, *h).await {
                Ok(Some(d)) => digests.push(d),
                Ok(None) => {}
                // Premier refus : on s'arrête et on garde les heures déjà lues.
                Err(e) if digests.is_empty() => return Err(e),
                Err(_) => break,
            }
        }
        let prix = echange::cours(&digests, ligue);
        if prix.len() <= 1 {
            return Err(indisponible(format!(
                "Pas d'échanges récents en {ligue} sur l'échange de devises."
            )));
        }
        let c = Cours {
            prix,
            jusqua: fin_des_heures(&digests, heures[0]),
        };
        // Toutes les heures lues : le calcul est réutilisable jusqu'à la prochaine heure.
        if digests.len() == heures.len() {
            *self.calcul.lock().unwrap_or_else(|e| e.into_inner()) = Some((cle, c.clone()));
        }
        Ok(c)
    }
}

/// Fin de la dernière heure comptée (unix). Le digest de l'heure `h` porte
/// `next_change_id = h + 3600` : c'est déjà la fin de l'heure, il ne faut rien y ajouter
/// (sinon l'overlay date les cours d'une heure dans le futur et affiche « à l'instant »).
fn fin_des_heures(digests: &[Digest], plus_recente: u64) -> u64 {
    digests
        .iter()
        .map(|d| d.next_change_id)
        .max()
        .unwrap_or(plus_recente + 3600)
}

/// Client HTTP de l'échange (même fournisseur de chiffrement que celui de poe.ninja).
pub fn client(version: &str) -> Result<reqwest::Client, AppError> {
    static CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    crate::forge_prices::partage(&CLIENT, || {
        crate::forge_prices::installer_chiffrement();
        reqwest::Client::builder()
            .user_agent(crate::forge_prices::user_agent(
                version,
                "outil personnel PoE 2 ; une requête par heure au plus",
            ))
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|e| indisponible(format!("Client HTTP indisponible ({e}).")))
    })
}

/// Cours de la ligue PoE 2 des Réglages (ou de `ligue` si donnée).
pub async fn cours(app: &AppHandle, ligue: Option<&str>) -> Result<(String, Cours), AppError> {
    let ligue = match ligue.map(str::trim).filter(|l| !l.is_empty()) {
        Some(l) => l.to_string(),
        None => app
            .state::<crate::settings::SettingsStore>()
            .get()
            .league_for(Game::Poe2)
            .to_string(),
    };
    let client = client(&app.package_info().version.to_string())?;
    let c = app.state::<Poe2Exchange>().cours(&client, &ligue).await?;
    Ok((ligue, c))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn digest(next_change_id: u64) -> Digest {
        Digest {
            next_change_id,
            markets: Vec::new(),
        }
    }

    /// Réponse réelle du 05/12/2026 : l'heure 07:00 UTC (1796454000) porte
    /// `next_change_id` = 08:00 UTC (1796457600), la fin de l'heure.
    #[test]
    fn les_cours_datent_de_la_fin_de_la_derniere_heure() {
        let digests = [digest(1_796_457_600), digest(1_796_454_000)];
        assert_eq!(fin_des_heures(&digests, 1_796_454_000), 1_796_457_600);
        assert!(fin_des_heures(&digests, 1_796_454_000) <= now_unix());
    }

    #[test]
    fn sans_digest_la_fin_de_l_heure_demandee() {
        assert_eq!(fin_des_heures(&[], 1_796_454_000), 1_796_457_600);
    }
}
