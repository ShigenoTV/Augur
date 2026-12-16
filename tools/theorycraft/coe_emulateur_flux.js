#!/usr/bin/env node
// Recoupement des Fluxes (1.0) de Forge (PoE 2) avec l'émulateur de Craft of Exile (beta.craftofexile.com).
//
// Forge ne simule pas le Flux pas à pas : un plan à Flux crafte le mod voulu sous un autre élément, puis le
// convertit une fois à la fin (`atelier::variantes_flux`). Ce plan suppose quatre règles, vérifiées ici sur
// l'émulateur (`Emulator.flux`), N fois par cas :
// 1. un seul mod convertible : il devient toujours son équivalent de `flux-coe.json` (même ligne) ;
// 2. deux mods convertibles : l'un ou l'autre, à chances égales (d'où l'objectif du solveur qui exige un
//    seul mod convertible) ;
// 3. le mod d'arrivée déjà présent : rien n'est converti ;
// 4. un mod fracturé n'est pas changé.
//
//     node tools/theorycraft/coe_emulateur_flux.js [essais]
//
// Utilise le Chromium et le Playwright préinstallés. Aucune donnée de l'émulateur n'est copiée.
const { chromium } = require('playwright');
const fs = require('fs');
const path = require('path');

const ANNEAU = 'Metadata/Items/Rings/FourRing3';
const lignes = JSON.parse(fs.readFileSync(path.join(__dirname, 'donnees', 'flux-coe.json'), 'utf8')).lignes;
const ELEMENTS = ['fire', 'cold', 'lightning', 'chaos'];
const equivalent = (id, vers) => {
  for (const l of lignes) {
    const e = l.indexOf(id);
    if (e >= 0 && e !== vers && l[vers]) return l[vers];
  }
  return null;
};

// nom, mods de l'objet, mod fracturé éventuel, Flux (élément d'arrivée), loi attendue du résultat
const CAS = [
  ['Blazing, froid seul', ['ColdResist5', 'IncreasedLife5'], null, 0, { [equivalent('ColdResist5', 0)]: 1 }],
  ['Void, foudre seule', ['LightningResist8', 'IncreasedLife5'], null, 3, { [equivalent('LightningResist8', 3)]: 1 }],
  ['Void, feu T5', ['FireResist5', 'IncreasedLife5'], null, 3, { [equivalent('FireResist5', 3)]: 1 }],
  ['Blazing, froid et foudre', ['ColdResist4', 'LightningResist6'], null, 0,
    { [equivalent('ColdResist4', 0)]: 0.5, [equivalent('LightningResist6', 0)]: 0.5 }],
  ['Chilling, feu déjà là', ['ColdResist3', 'FireResist7'], null, 1, { '(rien)': 1 }],
  ['Crackling, feu fracturé', ['FireResist6', 'IncreasedLife5'], 'FireResist6', 2, { '(rien)': 1 }],
];

async function main() {
  const essais = Number(process.argv[2] || 2000);
  const navigateur = await chromium.launch();
  const page = await navigateur.newPage();
  await page.goto('https://beta.craftofexile.com/?game=poe2', { waitUntil: 'networkidle', timeout: 120000 });
  let ko = 0;
  for (const [nom, mods, fracture, vers, loi] of CAS) {
    const r = await page.evaluate(([base, mods, fracture, tag, essais]) => {
      const b = coedata.items.entries.find((x) => x.key === base);
      const idMod = (k) => DataManager.getEntryFromDict(coedata.mods, k).id;
      Notices.show = () => {};
      Emulator.setModpool(ModsManager.categorizeModpool(ModsManager.getModpool(b.class, true, true)));
      const compte = {};
      for (let n = 0; n < essais; n++) {
        const item = new GameItem(b.id, 82, null, []);
        item.rarity = ItemRarity.RARE;
        for (const k of mods) item.addModifier(idMod(k));
        if (fracture) item.getModifiers().find((m) => m.key === fracture).fractured = true;
        item.updateItemState(false);
        Emulator.setItem(item);
        Emulator.flux(tag);
        const apres = Emulator._item.getModifiers().map((m) => m.key);
        const nouveaux = apres.filter((k) => !mods.includes(k));
        const cle = nouveaux.length ? nouveaux.join('+') : '(rien)';
        compte[cle] = (compte[cle] || 0) + 1;
      }
      return compte;
    }, [ANNEAU, mods, fracture, ELEMENTS[vers], essais]);
    let pire = 0;
    for (const k of new Set([...Object.keys(loi), ...Object.keys(r)])) {
      const p = loi[k] || 0;
      const q = (r[k] || 0) / essais;
      const s = Math.sqrt(Math.max(p * (1 - p), 1e-9) / essais);
      pire = Math.max(pire, Math.abs(p - q) / s);
    }
    const ok = pire <= 4.5;
    ko += !ok;
    console.log(`${ok ? 'OK' : 'ÉCART'} ${nom} : attendu ${JSON.stringify(loi)}, émulateur ${JSON.stringify(r)} (${pire.toFixed(1)} σ)`);
  }
  await navigateur.close();
  process.exit(ko ? 1 : 0);
}

main().catch((e) => { console.error(e); process.exit(2); });
