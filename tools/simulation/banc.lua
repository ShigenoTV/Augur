-- Banc : chaque cas du plan dans un build vierge (niveau 90, ennemi sans
-- résistance ni armure), sorties de PoB PoE 2 et XML du build pour Augur.
local ici = arg and arg[0] and arg[0]:match("^(.*)/") or "."
dofile(ici .. "/pob2.lua")
local sim = os.getenv("SIM") or error("SIM : dossier de travail")
local dk = require "dkjson"
local plan = dk.decode(io.open(sim .. "/plan.json"):read("*a"))
local outdir = sim .. "/builds"
local res = {}
local CONFIG = { enemyIsBoss = "None", enemyFireResist = 0, enemyColdResist = 0, enemyLightningResist = 0,
  enemyChaosResist = 0, enemyArmour = 0, enemyEvasion = 0, enemyPhysicalReduction = 0 }
for i, p in ipairs(plan) do
  local ok, err = pcall(function()
    newBuild()
    build.characterLevel = 90
    build.characterLevelAutoMode = false
    for k, v in pairs(CONFIG) do build.configTab.input[k] = v end
    build.configTab:BuildModList()
    if p.arme then
      build.itemsTab:CreateDisplayItemFromRaw("Rarity: Normal\n" .. p.arme .. "\n" .. p.arme)
      build.itemsTab:AddDisplayItem()
    end
    for _, it in ipairs(p.objets or {}) do
      build.itemsTab:CreateDisplayItemFromRaw(it)
      build.itemsTab:AddDisplayItem()
    end
    build.skillsTab:PasteSocketGroup(p.gemmes)
    build.mainSocketGroup = 1
    build.buildFlag = true
    runCallback("OnFrame")
    -- Effet de la gemme que calcule Augur (le tir d'une munition, l'explosion d'un piège).
    if p.cible then
      local grp = build.skillsTab.socketGroupList[1]
      for idx, s in ipairs(grp.displaySkillList or {}) do
        if s.activeEffect.grantedEffect.id == p.cible and idx ~= (grp.mainActiveSkill or 1) then
          grp.mainActiveSkill = idx
          build.buildFlag = true
          runCallback("OnFrame")
          break
        end
      end
    end
    local o = build.calcsTab.mainOutput
    local sk = build.calcsTab.mainEnv.player.mainSkill
    local h = o.MainHand or o
    local brut = 0
    for _, t in ipairs{"Physical", "Lightning", "Cold", "Fire", "Chaos"} do
      brut = brut + ((h[t .. "Min"] or 0) + (h[t .. "Max"] or 0)) / 2
    end
    local actif = nil
    if p.supportId and sk then
      actif = false
      for _, e in ipairs(sk.effectList or {}) do
        if e.grantedEffect and e.grantedEffect.id == p.supportId then actif = true end
      end
    end
    local r = { support = p.support, support_actif = actif, name = p.name, skillId = p.skillId, cible = p.cible,
      cas = p.cas, TotalDPS = o.TotalDPS, Speed = o.Speed, CritChance = h.CritChance,
      CritMultiplier = h.CritMultiplier, brut = brut }
    local fichier = string.format("%s/%04d.xml", outdir, i)
    local f = io.open(fichier, "w") f:write(build:SaveDB("x")) f:close()
    r.fichier = fichier
    res[#res + 1] = r
  end)
  if not ok then res[#res + 1] = { name = p.name, cas = p.cas, support = p.support, erreur = tostring(err) } end
  if i % 250 == 0 then io.stderr:write(i .. "/" .. #plan .. "\n") end
end
local f = io.open(sim .. "/pob.json", "w") f:write(dk.encode(res)) f:close()
