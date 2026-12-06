#!/usr/bin/env node
// Mods « élevés » de l'Orb of Dominance de PoE 1 (mod d'influence d'origine -> mod élevé), relevés dans
// l'émulateur de Craft of Exile (`coedata.mods.elevations`).
//
//     node tools/gamedata/elevations_poe1.js > crates/poe2-core/data/elevations-poe1.json
//
// Utilise le Chromium et le Playwright préinstallés.
const { chromium } = require('playwright');

(async () => {
  const navigateur = await chromium.launch();
  const page = await navigateur.newPage();
  await page.goto('https://beta.craftofexile.com/?game=poe1', { waitUntil: 'networkidle', timeout: 120000 });
  const paires = await page.evaluate(() => {
    const cle = (id) => DataManager.getEntryFromId(coedata.mods, id, false)?.key ?? null;
    return Object.entries(coedata.mods.elevations).map(([a, b]) => [cle(a), cle(b)]);
  });
  const sortie = {
    source: 'Craft of Exile, coedata.mods.elevations (PoE 1), Orb of Dominance',
    elevations: paires.filter(([a, b]) => a && b).sort(),
  };
  console.log(JSON.stringify(sortie, null, 0));
  await navigateur.close();
})().catch((e) => { console.error(e); process.exit(1); });
