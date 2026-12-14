-- Enveloppe d'Augur autour de Path of Building PoE 2, sans fenêtre.
-- Reprend HeadlessWrapper.lua de PoB. Le dossier du paquet est AUGUR_BASE : les
-- chemins relatifs de PoB (Data/…, TreeData/…) y sont recalés, sans toucher au
-- dossier courant du processus.

local base = AUGUR_BASE
local function abs(chemin)
	if type(chemin) ~= "string" or chemin:match("^/") or chemin:match("^%a:[/\\]") then
		return chemin
	end
	return base .. "/src/" .. chemin:gsub("^%./", "")
end
local io_open, io_lines, l_loadfile, l_dofile = io.open, io.lines, loadfile, dofile
io.open = function(chemin, mode) return io_open(abs(chemin), mode) end
io.lines = function(chemin, ...) if chemin == nil then return io_lines() end return io_lines(abs(chemin), ...) end
loadfile = function(chemin) return l_loadfile(abs(chemin)) end
dofile = function(chemin) return l_dofile(abs(chemin)) end
package.path = base .. "/src/?.lua;" .. base .. "/runtime/lua/?.lua;" .. base .. "/runtime/lua/?/init.lua"
package.cpath = ""
-- Aucune requête réseau ni processus externe depuis PoB.
os.execute = function() return nil end
io.popen = nil

arg = {}
dofile("_SimpleGraphic.def.lua")
function GetVirtualScreenSize() return 1920, 1080 end
function GetScriptPath() return base .. "/src" end
function GetRuntimePath() return base .. "/runtime" end
function GetUserPath() return base .. "/user" end
function GetWorkDir() return base .. "/src" end
Inflate = AUGUR_INFLATE
Deflate = AUGUR_DEFLATE
ConPrintf = function() end
ConPrintTable = function() end

__callbackTable__ = { }
function runCallback(name, ...)
	if __callbackTable__[name] then
		return __callbackTable__[name](...)
	elseif __mainObject__ and __mainObject__[name] then
		return __mainObject__[name](__mainObject__, ...)
	end
end
local l_require = require
function require(name)
	if name == "lcurl.safe" then return end
	return l_require(name)
end

dofile("Launch.lua")
__mainObject__.continuousIntegrationMode = false
runCallback("OnInit")
runCallback("OnFrame")
if __mainObject__.promptMsg then error(__mainObject__.promptMsg, 0) end

local function erreur_pob()
	local msg = __mainObject__.promptMsg
	__mainObject__.promptMsg = nil
	return msg
end

local build = nil

-- DPS combiné comme le tri des gemmes de PoB (Modules/Data.lua) : celui du
-- personnage plus celui de ses minions. Pour une compétence de minions, PoB met
-- leur DPS dans `out.Minion` et laisse celui du personnage à 0.
local function dps_combine(out)
	return (out.CombinedDPS or 0) + (out.Minion and out.Minion.CombinedDPS or 0)
end

-- EHP comme pour PoE 2 : moyenne des plus gros coups encaissables des cinq types.
-- Le TotalEHP de PoB dépend de l'ennemi configuré (boss par défaut) : quand ce
-- dernier tue en un coup, il ne bouge plus quoi qu'on change.
local TYPES_COUPS = { "Physical", "Fire", "Cold", "Lightning", "Chaos" }
local function ehp(out)
	local somme, n = 0, 0
	for _, t in ipairs(TYPES_COUPS) do
		local v = out[t .. "MaximumHitTaken"]
		if type(v) == "number" and v == v and v < math.huge then
			somme, n = somme + v, n + 1
		end
	end
	if n == 0 then return out.TotalEHP or 0 end
	return somme / n
end

function augur_version()
	return launch.versionNumber
end

-- Compétence choisie dans Augur : groupe (1 = premier groupe du set actif) et
-- identifiants d'effet acceptés, dans l'ordre (l'effet qui frappe d'abord).
function choisir(choix)
	if not choix or not choix.groupe then return end
	local grp = build.skillsTab.socketGroupList[choix.groupe]
	if not grp then return end
	build.mainSocketGroup = choix.groupe
	local trouve = nil
	for _, id in ipairs(choix.ids or {}) do
		for idx, s in ipairs(grp.displaySkillList or {}) do
			if s.activeEffect and s.activeEffect.grantedEffect.id == id then trouve = idx break end
		end
		if trouve then break end
	end
	grp.mainActiveSkill = trouve or 1
	build.buildFlag = true
	runCallback("OnFrame")
end

function augur_load(args)
	local xml, choix = args.xml, args.choix
	-- Un build sur un arbre absent du paquet est recalé sur le dernier arbre, comme
	-- le fait la conversion de PoB.
	xml = xml:gsub('treeVersion="([^"]+)"', function(v)
		local f = io.open("TreeData/" .. v .. "/tree.lua", "r")
		if f then f:close() return nil end
		return 'treeVersion="' .. latestTreeVersion .. '"'
	end)
	__mainObject__.main:SetMode("BUILD", false, "", xml)
	runCallback("OnFrame")
	local msg = erreur_pob()
	if msg then error(msg, 0) end
	build = __mainObject__.main.modes["BUILD"]
	if not build or not build.calcsTab or not build.calcsTab.mainOutput then
		error("Path of Building n'a pas pu calculer ce build.", 0)
	end
	choisir(choix)
	local out = build.calcsTab.mainOutput
	local skill = build.calcsTab.mainEnv and build.calcsTab.mainEnv.player.mainSkill
	return {
		className = build.spec and build.spec.curClassName or nil,
		ascendancy = build.spec and build.spec.curAscendClassName or nil,
		level = build.characterLevel,
		mainSkill = skill and skill.activeEffect and skill.activeEffect.grantedEffect.name or nil,
		treeVersion = build.spec and build.spec.treeVersion or nil,
		fullDps = out.FullDPS,
		combinedDps = dps_combine(out),
		life = out.Life,
		ehp = ehp(out),
	}
end

local RESISTANCES = { "Fire", "Cold", "Lightning", "Chaos" }

local function resume(out)
	local r = {
		fullDps = out.FullDPS or 0,
		combinedDps = dps_combine(out),
		life = out.Life or 0,
		energyShield = out.EnergyShield or 0,
		mana = out.Mana or 0,
		ehp = ehp(out),
		resistances = {},
	}
	for _, e in ipairs(RESISTANCES) do
		local final = out[e .. "Resist"] or 0
		r.resistances[e:lower()] = { value = final, cap = final + (out["Missing" .. e .. "Resist"] or 0) }
	end
	return r
end

-- Même règle que matchFlags (Modules/Build.lua, locale à ce fichier dans PoB).
local function matchFlags(reqFlags, notFlags, flags)
	if type(reqFlags) == "string" then reqFlags = { reqFlags } end
	for _, flag in ipairs(reqFlags or {}) do
		if not flags[flag] then return false end
	end
	if type(notFlags) == "string" then notFlags = { notFlags } end
	for _, flag in ipairs(notFlags or {}) do
		if flags[flag] then return false end
	end
	return true
end

-- Lignes de comparaison de PoB (celles de son infobulle), sans les couleurs.
local function lignes(avant, apres)
	local res = {}
	-- PoE 2 : les drapeaux de la compétence sont portés par son jeu de stats.
	local sk = build.calcsTab.mainEnv.player.mainSkill
	local flags = sk and (sk.skillFlags or (sk.activeEffect and sk.activeEffect.statSet and sk.activeEffect.statSet.skillFlags)) or {}
	for _, s in ipairs(build.displayStats) do
		if s.stat and s.label and matchFlags(s.flag, s.notFlag, flags) and not s.childStat and s.stat ~= "SkillDPS" then
			local a, b = avant[s.stat] or 0, apres[s.stat] or 0
			if type(a) == "number" and type(b) == "number" and math.abs(b - a) > 0.001 and (not s.condFunc or s.condFunc(b, apres) or s.condFunc(a, avant)) then
				table.insert(res, { label = s.label, before = a, after = b, lowerIsBetter = s.lowerIsBetter and true or false })
			end
		end
	end
	return res
end

-- Emplacements essayés pour l'objet : les deux anneaux, les deux mains pour une
-- arme à une main, sur le jeu d'armes actif du build.
local function emplacements(item)
	local principal = item:GetPrimarySlot()
	local liste = { principal }
	if principal == "Ring 1" then liste = { "Ring 1", "Ring 2" } end
	if principal == "Weapon 1" and not (item.base.tags and item.base.tags.two_hand_weapon) then
		liste = { "Weapon 1", "Weapon 2" }
	end
	local set = build.itemsTab.activeItemSet and build.itemsTab.activeItemSet.weaponSet or 1
	if set > 1 then
		for i, nom in ipairs(liste) do
			if nom:match("^Weapon") then liste[i] = weaponSetSlotName(nom, set) end
		end
	end
	return liste
end

function augur_compare(texte)
	if not build then error("Aucun build chargé.", 0) end
	local item = new("Item"):Item(texte)
	if not item.base then return { error = "Path of Building ne reconnaît pas cet objet." } end
	item:BuildModList()
	local principal = item:GetPrimarySlot()
	if principal == "Jewel" or principal == "Flask 1" or principal == "Charm" or (item.base.type == "Charm") then
		return { error = "Les joyaux, flacons et charmes ne sont pas comparés." }
	end
	local calcFunc, avant = build.calcsTab:GetMiscCalculator()
	avant = calcFunc({}, true)
	local res = { before = resume(avant), slots = {} }
	for _, nom in ipairs(emplacements(item)) do
		local slot = build.itemsTab.slots[nom]
		if slot then
			local porte = build.itemsTab.items[slot.selItemId]
			local apres = calcFunc({ repSlotName = nom, repItem = item }, true)
			table.insert(res.slots, {
				slot = nom,
				equipped = porte and porte.name or nil,
				after = resume(apres),
				lines = lignes(avant, apres),
			})
		end
	end
	return res
end
