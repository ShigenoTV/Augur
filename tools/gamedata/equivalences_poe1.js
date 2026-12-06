#!/usr/bin/env node
// Table des mods « de même tier » d'un autre élément pour le changement d'élément Harvest de PoE 1
// (« Change a modifier that grants Cold Resistance into a similar-tier modifier that grants Fire
// Resistance »…), relevée dans l'émulateur de Craft of Exile (`coedata.mods.equivalencies`).
//
//     node tools/gamedata/equivalences_poe1.js > crates/poe2-core/data/equivalences-poe1.json
//
// Utilise le Chromium et le Playwright préinstallés. Seules les positions où au moins deux éléments ont
// un mod sont gardées ; les listes restent alignées (même position = même tier).
const { chromium } = require('playwright');

(async () => {
  const navigateur = await chromium.launch();
  const page = await navigateur.newPage();
  await page.goto('https://beta.craftofexile.com/?game=poe1', { waitUntil: 'networkidle', timeout: 120000 });
  const r = await page.evaluate(() => {
    const cle = (id) => (id == null ? null : DataManager.getEntryFromId(coedata.mods, id).key);
    const conv = coedata.methods.harvest.convert;
    const groupe = (nom) => conv.find((c) => c.name.startsWith(`${nom} to`)).from;
    const listes = {};
    for (const e of ['Fire', 'Cold', 'Lightning']) {
      listes[e] = coedata.mods.equivalencies[groupe(e)].map(cle);
    }
    return listes;
  });
  const n = r.Fire.length;
  const garder = [...Array(n).keys()].filter((i) => ['Fire', 'Cold', 'Lightning'].filter((e) => r[e][i]).length >= 2);
  const sortie = {
    source: 'Craft of Exile, coedata.mods.equivalencies (PoE 1), Harvest « Change … into a similar-tier modifier »',
  };
  for (const e of ['Fire', 'Cold', 'Lightning']) sortie[e] = garder.map((i) => r[e][i]);
  console.log(JSON.stringify(sortie, null, 0));
  await navigateur.close();
})().catch((e) => { console.error(e); process.exit(1); });
