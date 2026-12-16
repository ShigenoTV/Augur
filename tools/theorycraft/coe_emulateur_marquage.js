#!/usr/bin/env node
// Recoupement du marquage (Forgemark, Bloodmark) puis Reforge de Forge (PoE 2) avec l'émulateur de Craft of
// Exile (beta.craftofexile.com).
//
// Chaque cas (exporté par le test `exporter_cas_marquage` de `forge::atelier`) donne une base, un objet Rare
// de départ, le mod marqué, le niveau de mod minimum de la matière et la loi exacte du mod tiré par le
// Reforge sur le moteur d'Augur. On marque puis on reforge N fois dans l'émulateur (`applyForgemark`,
// `reforge`), et on compare les fréquences du mod tiré à cette loi (distance en variation totale, et le
// plus gros écart par mod en nombre d'écarts-types).
//
//     CAS=cas.json cargo test -p poe2-core --release --lib exporter_cas_marquage -- --ignored
//     node tools/theorycraft/coe_emulateur_marquage.js cas.json [essais]
//
// Utilise le Chromium et le Playwright préinstallés. Aucune donnée de l'émulateur n'est copiée.
const { chromium } = require('playwright');
const fs = require('fs');

async function main() {
  const cas = JSON.parse(fs.readFileSync(process.argv[2], 'utf8'));
  const essais = Number(process.argv[3] || 20000);
  const navigateur = await chromium.launch();
  const page = await navigateur.newPage();
  await page.goto('https://beta.craftofexile.com/?game=poe2', { waitUntil: 'networkidle', timeout: 120000 });
  let pire = 0;
  for (const c of cas) {
    const r = await page.evaluate(([c, essais]) => {
      const base = coedata.items.entries.find((x) => x.key === c.base);
      const idMod = (k) => DataManager.getEntryFromDict(coedata.mods, k).id;
      Notices.show = () => {};
      Emulator.setModpool(ModsManager.categorizeModpool(ModsManager.getModpool(base.class, true, true)));
      const compte = {};
      let echecs = 0;
      let nonFracture = 0;
      for (let n = 0; n < essais; n++) {
        const depart = new GameItem(base.id, c.ilvl, null, []);
        depart.rarity = ItemRarity.RARE;
        for (const k of c.depart) depart.addModifier(idMod(k));
        depart.updateItemState(false);
        Emulator.setItem(depart);
        const avant = new Set(Emulator._item.getModifiers().map((m) => m.key));
        Emulator.applyForgemark(c.marque, c.niveau > 0 ? c.niveau : null, c.sang, false);
        const ok = Emulator.reforge();
        const nouveau = Emulator._item.getModifiers().filter((m) => !m.marked && (m.fractured || !avant.has(m.key)));
        if (ok !== true || nouveau.length !== 1) { echecs++; continue; }
        if (!nouveau[0].fractured) nonFracture++;
        compte[nouveau[0].key] = (compte[nouveau[0].key] || 0) + 1;
      }
      return { compte, echecs, nonFracture };
    }, [c, essais]);
    const n = essais - r.echecs;
    const cles = new Set([...Object.keys(c.loi), ...Object.keys(r.compte)]);
    let tv = 0;
    let z = 0;
    let pireMod = '';
    const absents = [];
    for (const k of cles) {
      const p = c.loi[k] || 0;
      const q = (r.compte[k] || 0) / n;
      tv += Math.abs(p - q) / 2;
      const s = Math.sqrt(Math.max(p * (1 - p), 1e-9) / n);
      const zk = Math.abs(p - q) / s;
      if (zk > z) { z = zk; pireMod = k; }
      if (!p && q) absents.push(k);
    }
    pire = Math.max(pire, z);
    console.log(`${c.nom} : ${Object.keys(c.loi).length} mods chez Augur, ${Object.keys(r.compte).length} tirés dans l'émulateur, ` +
      `variation totale ${(tv * 100).toFixed(2)} %, plus gros écart ${z.toFixed(1)} σ (${pireMod}), échecs ${r.echecs}, non fracturés ${r.nonFracture}` +
      (absents.length ? `, absents d'Augur : ${absents.join(', ')}` : ''));
  }
  await navigateur.close();
  process.exit(pire > 4.5 ? 1 : 0);
}

main().catch((e) => { console.error(e); process.exit(2); });
