-- Helpers of script API 1 written in Lua: the extras added to math, string
-- and table, class, inspect, and pcall / xpcall / coroutine.resume that
-- let the watchdog's error through. Run once per Lua state; each mod gets
-- copies of the tables (runtime.rs, sandbox.rs).

local expired = expired

-- A finalizer (`__gc`) runs with Lua's hooks off, where the watchdog cannot
-- stop it, and also when the game drops the scripts after their last call:
-- no table of a mod may have one. Lua marks a table for finalizing only when
-- its metatable has `__gc` as it is set, so checking here is enough. The
-- helpers below use this one too (`class` copies a parent's `__` fields).
local rawsetmetatable = setmetatable
local function setmetatable(t, mt)
  if type(mt) == "table" and rawget(mt, "__gc") ~= nil then
    error("setmetatable: a metatable with __gc is not allowed", 2)
  end
  return rawsetmetatable(t, mt)
end

local M, S, T = {}, {}, {}

function M.clamp(v, lo, hi)
  if v < lo then return lo elseif v > hi then return hi end
  return v
end

function M.lerp(a, b, t) return a + (b - a) * t end

function M.round(v, step)
  step = step or 1
  return math.floor(v / step + 0.5) * step
end

function M.sign(v)
  if v > 0 then return 1 elseif v < 0 then return -1 end
  return 0
end

function M.dist(x1, z1, x2, z2)
  local dx, dz = x2 - x1, z2 - z1
  return math.sqrt(dx * dx + dz * dz)
end

function M.dist3(x1, y1, z1, x2, y2, z2)
  local dx, dy, dz = x2 - x1, y2 - y1, z2 - z1
  return math.sqrt(dx * dx + dy * dy + dz * dz)
end

-- Yaw: 0 looks along -z, 90 along +x.
function M.yaw(x1, z1, x2, z2)
  local d = math.deg(math.atan(x2 - x1, z1 - z2))
  if d < 0 then d = d + 360 end
  return d
end

function M.forward(yaw)
  local r = math.rad(yaw)
  return math.sin(r), -math.cos(r)
end

function M.angleDiff(a, b)
  local d = (b - a) % 360
  if d > 180 then d = d - 360 end
  return d
end

function S.split(s, sep, plain)
  sep = sep or ","
  local out = {}
  if sep == "" then
    for c in s:gmatch(".") do out[#out + 1] = c end
    return out
  end
  local literal = plain ~= false
  local i = 1
  while true do
    local a, b = string.find(s, sep, i, literal)
    if not a or b < a then
      out[#out + 1] = string.sub(s, i)
      return out
    end
    out[#out + 1] = string.sub(s, i, a - 1)
    i = b + 1
  end
end

function S.trim(s) return (s:match("^%s*(.-)%s*$")) end

function S.startsWith(s, prefix) return string.sub(s, 1, #prefix) == prefix end

function S.endsWith(s, suffix) return #suffix == 0 or string.sub(s, -#suffix) == suffix end

-- Keys in a stable order where they can be compared (Lua's own order
-- of string keys changes from run to run).
local function sorted_keys(t)
  local keys = {}
  for k in next, t do keys[#keys + 1] = k end
  table.sort(keys, function(a, b)
    local ta, tb = type(a), type(b)
    if ta ~= tb then return ta < tb end
    if ta == "number" or ta == "string" then return a < b end
    return false
  end)
  return keys
end

function T.copy(t)
  local out = {}
  for k, v in next, t do out[k] = v end
  return setmetatable(out, getmetatable(t))
end

function T.deepcopy(t)
  local done = {}
  local function copy(v)
    if type(v) ~= "table" then return v end
    if done[v] then return done[v] end
    local out = {}
    done[v] = out
    for k, x in next, v do out[copy(k)] = copy(x) end
    return setmetatable(out, getmetatable(v))
  end
  return copy(t)
end

function T.keys(t) return sorted_keys(t) end

function T.values(t)
  local out = {}
  for _, k in ipairs(sorted_keys(t)) do out[#out + 1] = t[k] end
  return out
end

function T.count(t)
  local n = 0
  for _ in next, t do n = n + 1 end
  return n
end

function T.find(t, value)
  for _, k in ipairs(sorted_keys(t)) do
    if t[k] == value then return k end
  end
  return nil
end

function T.contains(t, value) return T.find(t, value) ~= nil end

function T.map(t, fn)
  local out = {}
  for i, v in ipairs(t) do out[i] = fn(v, i) end
  return out
end

function T.filter(t, fn)
  local out = {}
  for i, v in ipairs(t) do
    if fn(v, i) then out[#out + 1] = v end
  end
  return out
end

function T.shuffle(t)
  for i = #t, 2, -1 do
    local j = math.random(i)
    t[i], t[j] = t[j], t[i]
  end
  return t
end

local function class(parent)
  local c = {}
  if parent then
    for k, v in next, parent do
      if type(k) == "string" and k:sub(1, 2) == "__" and k ~= "__index" then c[k] = v end
    end
  end
  c.__index = c
  c.super = parent
  return setmetatable(c, {
    __index = parent,
    __call = function(cls, ...)
      local o = setmetatable({}, cls)
      if cls.init then cls.init(o, ...) end
      return o
    end,
  })
end

local function inspect(value, depth)
  depth = depth or 3
  local seen = {}
  local go
  local function key(k)
    if type(k) == "string" and k:match("^[%a_][%w_]*$") then return k end
    return "[" .. go(k, depth) .. "]"
  end
  go = function(v, d)
    local t = type(v)
    if t == "string" then return (string.format("%q", v):gsub("\\\n", "\\n")) end
    if t ~= "table" then return tostring(v) end
    if seen[v] then return "<cycle>" end
    if d >= depth then return "{...}" end
    seen[v] = true
    local parts, n = {}, rawlen(v)
    for i = 1, n do parts[#parts + 1] = go(rawget(v, i), d + 1) end
    for _, k in ipairs(sorted_keys(v)) do
      if not (math.type(k) == "integer" and k >= 1 and k <= n) then
        parts[#parts + 1] = key(k) .. " = " .. go(rawget(v, k), d + 1)
      end
    end
    seen[v] = nil
    return "{" .. table.concat(parts, ", ") .. "}"
  end
  return go(value, 0)
end

-- The watchdog's error stops the handler even through pcall.
local function rethrow(ok, ...)
  if not ok and expired() then error((...), 0) end
  return ok, ...
end

-- An xpcall handler does not run once the watchdog's time is up: Lua calls
-- it for the watchdog's error with its hooks off, so a handler that loops
-- could not be stopped. The error goes on as it is.
local function guarded(h)
  if type(h) ~= "function" then return h end
  return function(e)
    if expired() then return e end
    return h(e)
  end
end

local rawpcall, rawxpcall, rawresume = pcall, xpcall, coroutine.resume

for k, f in next, S do string[k] = f end
getmetatable("").__metatable = false

return {
  math = M,
  string = S,
  table = T,
  class = class,
  inspect = inspect,
  pcall = function(f, ...) return rethrow(rawpcall(f, ...)) end,
  xpcall = function(f, h, ...) return rethrow(rawxpcall(f, guarded(h), ...)) end,
  setmetatable = setmetatable,
  resume = function(co, ...) return rethrow(rawresume(co, ...)) end,
}
