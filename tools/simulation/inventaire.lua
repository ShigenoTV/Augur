-- Gemmes actives, supports et bases d'armes de PoB PoE 2 : SIM/gems.json,
-- SIM/supports.json, SIM/bases.json.
local ici = arg and arg[0] and arg[0]:match("^(.*)/") or "."
dofile(ici .. "/pob2.lua")
local sim = os.getenv("SIM") or error("SIM : dossier de travail")
local dk = require "dkjson"
local gems, supports, bases = {}, {}, {}
for id, g in pairs(data.gems) do
  local ge = g.grantedEffect
  if ge and (ge.support or g.tags.support) then
    supports[#supports + 1] = { id = id, name = g.name, skillId = ge.id }
  elseif ge then
    local wt, st = {}, {}
    for k in pairs(ge.weaponTypes or {}) do wt[#wt + 1] = k end
    for k in pairs(ge.skillTypes or {}) do
      for n, i in pairs(SkillType) do if i == k then st[#st + 1] = n end end
    end
    gems[#gems + 1] = { id = id, name = g.name, skillId = ge.id, weaponTypes = wt, types = st }
  end
end
for name, b in pairs(data.itemBases) do
  if b.weapon then bases[b.name or name] = { id = name, type = b.type, sub = b.subType, req = b.req and b.req.level } end
end
local function ecrire(nom, v) local f = io.open(sim .. "/" .. nom, "w") f:write(dk.encode(v)) f:close() end
ecrire("gems.json", gems)
ecrire("supports.json", supports)
ecrire("bases.json", bases)
io.stderr:write(#gems .. " gemmes actives, " .. #supports .. " supports\n")
