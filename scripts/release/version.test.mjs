// Tests du calcul et de l'écriture du numéro de version : node --test scripts/release/
import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { appliquer, calculer, comparer, FICHIERS, lireVersion } from "./version.mjs";

test("incrémente le dernier chiffre de la dernière version publiée", () => {
  assert.equal(calculer({ publiee: "0.1.58", application: "0.1.58" }), "0.1.59");
  assert.equal(calculer({ publiee: "0.1.9", application: "0.1.9" }), "0.1.10");
});

test("garde une version déjà montée par une PR", () => {
  assert.equal(calculer({ publiee: "0.1.58", application: "0.2.0" }), "0.2.0");
  // Une application en retard sur la release (cas impossible en pratique) ne fait pas reculer.
  assert.equal(calculer({ publiee: "0.1.58", application: "0.1.50" }), "0.1.59");
});

test("version demandée : acceptée si supérieure, refusée sinon", () => {
  assert.equal(calculer({ publiee: "0.1.58", application: "0.1.58", demandee: "1.0.0" }), "1.0.0");
  assert.throws(() => calculer({ publiee: "0.1.58", demandee: "0.1.58" }), /pas supérieure/);
  assert.throws(() => calculer({ publiee: "0.1.58", demandee: "0.1.5" }), /pas supérieure/);
  assert.throws(() => calculer({ publiee: "0.1.58", demandee: "v0.2.0" }), /invalide/);
  assert.throws(() => calculer({ publiee: "0.1.58", demandee: "0.2.0-beta.1" }), /invalide/);
});

test("comparaison numérique, pas alphabétique", () => {
  assert.ok(comparer("0.1.10", "0.1.9") > 0);
  assert.equal(comparer("1.2.3", "1.2.3"), 0);
});

function fauxDepot(version) {
  const racine = mkdtempSync(join(tmpdir(), "augur-version-"));
  mkdirSync(join(racine, "apps/desktop/src-tauri"), { recursive: true });
  writeFileSync(
    join(racine, FICHIERS.tauri),
    `{\n  "productName": "Augur",\n  "version": "${version}",\n  "plugins": { "x": { "version": "9.9.9" } }\n}\n`,
  );
  writeFileSync(join(racine, FICHIERS.paquet), `{\n  "name": "@augur/desktop",\n  "version": "${version}",\n  "private": true\n}\n`);
  writeFileSync(
    join(racine, FICHIERS.cargo),
    `[package]\nname = "augur-desktop"\nversion = "${version}"\n\n[dependencies]\nserde = { version = "1" }\n`,
  );
  writeFileSync(
    join(racine, FICHIERS.verrou),
    `[[package]]\nname = "augur-contracts"\nversion = "0.1.0"\n\n[[package]]\nname = "augur-desktop"\nversion = "${version}"\ndependencies = [\n "serde",\n]\n`,
  );
  return racine;
}

test("écrit la version dans les quatre fichiers, et seulement aux bons endroits", () => {
  const racine = fauxDepot("0.1.58");
  const modifies = appliquer("0.1.59", racine);
  assert.deepEqual(modifies.sort(), Object.values(FICHIERS).sort());
  assert.equal(lireVersion(racine), "0.1.59");
  const lire = (f) => readFileSync(join(racine, f), "utf8");
  assert.match(lire(FICHIERS.tauri), /"version": "9.9.9"/);
  assert.match(lire(FICHIERS.paquet), /"version": "0.1.59"/);
  assert.match(lire(FICHIERS.cargo), /^version = "0.1.59"$/m);
  assert.match(lire(FICHIERS.cargo), /serde = \{ version = "1" \}/);
  assert.match(lire(FICHIERS.verrou), /name = "augur-contracts"\nversion = "0.1.0"/);
  assert.match(lire(FICHIERS.verrou), /name = "augur-desktop"\nversion = "0.1.59"/);
  assert.deepEqual(appliquer("0.1.59", racine), [], "deuxième passage sans effet");
});

test("le vrai dépôt a ses quatre emplacements de version", () => {
  // Échoue si un fichier change de forme et que le workflow de release ne saurait plus le mettre à jour.
  const v = lireVersion();
  assert.deepEqual(appliquer(v), []);
});
