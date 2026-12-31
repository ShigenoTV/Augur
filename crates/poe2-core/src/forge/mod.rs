//! Forge : le planificateur de craft (produit 2 du plan fondateur).
//!
//! Ce module est le moteur exact, repris de poe2-craft-assistant (crate
//! `craft-core`, même auteur) : modèle d'objet, tirage pondéré, monnaies et
//! Omens, objectif, simulation de Monte-Carlo. Il ne lit aucune donnée : le
//! pool d'affixes d'une base (poids compris) lui est fourni déjà résolu.
//! Cadrage : `docs/forge/cadrage.md`.
//!
//! - [`moteur`] : objet en cours de craft, pool d'affixes d'une base, effet
//!   exact de chaque monnaie (`AffixPool::apply`).
//! - [`donnees`] : pool d'une base à partir des tables RePoE et des poids
//!   poe2db (mods sans poids listés à part, jamais inventés).
//! - [`objectif`] : « ces groupes d'affixes, à tel tier ou mieux ».
//! - [`monte_carlo`] : simulation parallèle, déterministe pour une graine.
//! - [`achat`] : « crafter ou acheter », recherche de l'objet visé sur le site de trade.
//! - [`atelier`] : ce que l'appli appelle (données embarquées, bases, affixes, plan).
//! - [`historique`] : plans calculés, à rouvrir ou supprimer, et plan suivi gardé au redémarrage.
//! - [`suivi`] : objet copié en jeu (Ctrl+Alt+C) → prochaine étape du plan actif.
//! - [`enchainement`] : essais enchaînés, « ça a marché » ou « raté » d'une copie à l'autre.
//!
//! Tout est indexé (`u16`) pour le chemin chaud ; aucune entrée-sortie.

pub mod achat;
pub mod atelier;
pub mod catalogue;
pub mod donnees;
pub mod enchainement;
pub mod generation;
pub mod historique;
pub mod monte_carlo;
pub mod moteur;
pub mod ninja;
pub mod objectif;
pub mod plan_build;
pub mod prix;
pub mod proposition;
pub mod reforge;
pub mod repartition;
pub mod solveur;
pub mod stock;
pub mod suivi;

pub use monte_carlo::*;
pub use moteur::*;
pub use objectif::*;
