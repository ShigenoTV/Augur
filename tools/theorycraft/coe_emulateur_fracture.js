#!/usr/bin/env node
// Recoupement de la Fracturing Orb PoE 2 avec l'émulateur de Craft of Exile (20/12/2026), pour la nature
// « fracturé » d'un mod voulu dans la Forge : chance que la vie d'un anneau Rare de 4, 5 ou 6 mods soit le mod
// fracturé, contre le modèle du solveur (1 / nombre de mods non désacralisés).
//
//     node tools/theorycraft/coe_emulateur_fracture.js
//
// Résultat du 20/12 (20 000 essais) : 0,257 / 0,196 / 0,168 contre 0,250 / 0,200 / 0,167.
// Utilise le Chromium et le Playwright préinstallés. Aucune donnée de l'émulateur n'est copiée.
const { chromium } = require('playwright');
(async () => {
  const b = await chromium.launch(); const p = await b.newPage();
  await p.goto('https://beta.craftofexile.com/?game=poe2', { waitUntil: 'networkidle', timeout: 120000 });
  const r = await p.evaluate(() => {
    Notices.show = () => {};
    const base = coedata.items.entries.find((x) => x.key === 'Metadata/Items/Rings/FourRing3');
    const idMod = (k) => DataManager.getEntryFromDict(coedata.mods, k)?.id;
    Emulator.setModpool(ModsManager.categorizeModpool(ModsManager.getModpool(base.class, true, true)));
    const cas = [
      ['IncreasedLife1', 'FireResist1', 'ColdResist1', 'LightningResist1'],
      ['IncreasedLife1', 'FireResist1', 'ColdResist1', 'LightningResist1', 'AddedPhysicalDamage1'],
      ['IncreasedLife1', 'FireResist1', 'ColdResist1', 'LightningResist1', 'AddedPhysicalDamage1', 'IncreasedMana1'],
    ];
    const res = { canFracturedVeiled: gameConstants.canFracturedVeiled, cas: [] };
    for (const mods of cas) {
      const manquants = mods.filter((k) => !idMod(k));
      let vie = 0; const N = 20000;
      for (let n = 0; n < N; n++) {
        const it = new GameItem(base.id, 82, null, []); it.rarity = ItemRarity.RARE;
        for (const k of mods) it.addModifier(idMod(k));
        it.updateItemState(false); Emulator.setItem(it);
        Emulator.fracture(1);
        const m = it.getModifiers().find((x) => x.key === 'IncreasedLife1');
        if (m && m.fractured) vie++;
      }
      res.cas.push({ n: mods.length, manquants, part: vie / N, modele: 1 / mods.length });
    }
    return res;
  });
  console.log(JSON.stringify(r)); await b.close();
})();
