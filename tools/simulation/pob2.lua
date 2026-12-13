-- Lanceur sans interface de Path of Building PoE 2, pour le banc de simulation.
-- Variables : POB2 (clone de PathOfBuilding-PoE2), SIM_LIB (dossier de lua-utf8.so),
-- SIM_USER (dossier utilisateur jetable de PoB).
local base = os.getenv("POB2") or error("POB2 : chemin du clone de PathOfBuilding-PoE2")
local function abs(chemin)
	if type(chemin) ~= "string" or chemin:match("^/") then return chemin end
	return base .. "/src/" .. chemin:gsub("^%./", "")
end
local io_open, io_lines, l_loadfile, l_dofile = io.open, io.lines, loadfile, dofile
io.open = function(c, m) return io_open(abs(c), m) end
io.lines = function(c, ...) if c == nil then return io_lines() end return io_lines(abs(c), ...) end
loadfile = function(c) return l_loadfile(abs(c)) end
dofile = function(c) return l_dofile(abs(c)) end
package.path = base .. "/src/?.lua;" .. base .. "/runtime/lua/?.lua;" .. base .. "/runtime/lua/?/init.lua"
package.cpath = (os.getenv("SIM_LIB") or ".") .. "/?.so"
os.execute = function() return nil end
arg = {}
dofile("_SimpleGraphic.def.lua")
function GetVirtualScreenSize() return 1920, 1080 end
function GetScriptPath() return base .. "/src" end
function GetRuntimePath() return base .. "/runtime" end
function GetUserPath() return os.getenv("SIM_USER") or "/tmp/augur-sim-user" end
function GetWorkDir() return base .. "/src" end
ConPrintf = function() end
ConPrintTable = function() end
__callbackTable__ = {}
function runCallback(name, ...)
	if __callbackTable__[name] then return __callbackTable__[name](...)
	elseif __mainObject__ and __mainObject__[name] then return __mainObject__[name](__mainObject__, ...) end
end
local l_require = require
function require(name) if name == "lcurl.safe" then return end return l_require(name) end
dofile("Launch.lua")
__mainObject__.continuousIntegrationMode = false
runCallback("OnInit")
runCallback("OnFrame")
if __mainObject__.promptMsg then error(__mainObject__.promptMsg, 0) end
io.stderr:write("PoB PoE 2 " .. tostring(launch.versionNumber) .. " prêt\n")

-- Build vierge.
function newBuild()
	if GlobalCache and GlobalCache.cachedData then wipeGlobalCache() end
	__mainObject__.main:SetMode("BUILD", false, "Simulation")
	runCallback("OnFrame")
	build = __mainObject__.main.modes["BUILD"]
end
