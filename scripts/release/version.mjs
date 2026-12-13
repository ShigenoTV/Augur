#!/usr/bin/env node
// Numéro de version d'Augur pour le workflow « Release » (un bouton).
//
//   node scripts/release/version.mjs calculer --publiee 0.1.58 [--demandee 0.2.0]
//     → écrit la version à publier sur la sortie standard.
//   node scripts/release/version.mjs appliquer 0.1.59
//     → met la version dans les quatre fichiers qui la portent.
//
// Règle de calcul : version demandée si elle est donnée (elle doit être
// supérieure à la dernière publiée) ; sinon, si une PR a déjà monté la version
// de l'application au-dessus de la dernière publiée, on la garde ; sinon on
// incrémente le dernier chiffre de la dernière publiée.
import { readFileSync, writeFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const RACINE = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const SEMVER = /^(\d+)\.(\d+)\.(\d+)$/;

export const FICHIERS = {
  tauri: "apps/desktop/src-tauri/tauri.conf.json",
  paquet: "apps/desktop/package.json",
  cargo: "apps/desktop/src-tauri/Cargo.toml",
  verrou: "Cargo.lock",
};
const CRATE = "augur-desktop";

function decouper(v) {
  const m = SEMVER.exec(v ?? "");
  if (!m) throw new Error(`Version invalide : « ${v} » (attendu X.Y.Z)`);
  return m.slice(1).map(Number);
}

export function comparer(a, b) {
  const [x, y] = [decouper(a), decouper(b)];
  for (let i = 0; i < 3; i++) if (x[i] !== y[i]) return x[i] - y[i];
  return 0;
}

export function suivante(v) {
  const [a, b, c] = decouper(v);
  return `${a}.${b}.${c + 1}`;
}

/** Version à publier (voir la règle en tête de fichier). */
export function calculer({ publiee, application, demandee }) {
  if (publiee) decouper(publiee);
  if (demandee) {
    decouper(demandee);
    if (publiee && comparer(demandee, publiee) <= 0) {
      throw new Error(`La version ${demandee} n'est pas supérieure à la dernière publiée (${publiee}).`);
    }
    return demandee;
  }
  if (!publiee) return application ?? "0.1.0";
  if (application && comparer(application, publiee) > 0) return application;
  return suivante(publiee);
}

/** Version actuelle de l'application (tauri.conf.json). */
export function lireVersion(racine = RACINE) {
  return JSON.parse(readFileSync(join(racine, FICHIERS.tauri), "utf8")).version;
}

function remplacerUneFois(texte, motif, remplacement, fichier) {
  let n = 0;
  const sortie = texte.replace(motif, (...g) => {
    n++;
    return remplacement(...g);
  });
  if (n !== 1) throw new Error(`${fichier} : ${n} emplacement(s) de version trouvés au lieu d'un.`);
  return sortie;
}

/** Écrit `version` dans les quatre fichiers ; renvoie la liste des fichiers modifiés. */
export function appliquer(version, racine = RACINE) {
  decouper(version);
  const modifies = [];
  const maj = (cle, transformer) => {
    const chemin = join(racine, FICHIERS[cle]);
    const avant = readFileSync(chemin, "utf8");
    const apres = transformer(avant);
    if (apres !== avant) {
      writeFileSync(chemin, apres);
      modifies.push(FICHIERS[cle]);
    }
  };
  // JSON : on ne touche qu'à la ligne de version pour garder la mise en forme.
  const json = (fichier) => (t) =>
    remplacerUneFois(t, /^(\s*"version"\s*:\s*")[^"]+(")/m, (_, a, b) => `${a}${version}${b}`, fichier);
  maj("tauri", json(FICHIERS.tauri));
  maj("paquet", json(FICHIERS.paquet));
  maj("cargo", (t) =>
    remplacerUneFois(t, /^(version\s*=\s*")[^"]+(")/m, (_, a, b) => `${a}${version}${b}`, FICHIERS.cargo),
  );
  maj("verrou", (t) =>
    remplacerUneFois(
      t,
      new RegExp(`(\\[\\[package\\]\\]\\nname = "${CRATE}"\\nversion = ")[^"]+(")`),
      (_, a, b) => `${a}${version}${b}`,
      FICHIERS.verrou,
    ),
  );
  return modifies;
}

function options(args) {
  const o = {};
  for (let i = 0; i < args.length; i += 2) {
    if (!args[i].startsWith("--")) throw new Error(`Argument inattendu : ${args[i]}`);
    o[args[i].slice(2)] = args[i + 1] || undefined;
  }
  return o;
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const [commande, ...reste] = process.argv.slice(2);
  try {
    if (commande === "calculer") {
      const o = options(reste);
      console.log(calculer({ publiee: o.publiee, demandee: o.demandee, application: lireVersion() }));
    } else if (commande === "appliquer" && reste.length === 1) {
      const modifies = appliquer(reste[0]);
      console.error(modifies.length ? `Version ${reste[0]} écrite dans : ${modifies.join(", ")}` : `Déjà en ${reste[0]}.`);
    } else {
      console.error("Usage : version.mjs calculer --publiee X.Y.Z [--demandee X.Y.Z] | appliquer X.Y.Z");
      process.exit(2);
    }
  } catch (e) {
    console.error(`::error::${e.message}`);
    process.exit(1);
  }
}
