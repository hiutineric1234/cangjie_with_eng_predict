-- lua/typing_stats.lua
-- Lightweight plain-TSV typing statistics & personal English->Chinese boost.
-- Records commits into <RimeUserDir>/cangjie_stats.tsv (no LevelDB lock risk):
--   source  key     word    count
--   en      thanks  多謝    4
--   cj      oiar    倉      5
-- In-memory boost updates immediately on every commit, while disk writes are
-- debounced (every 10 commits or 15 seconds, plus on session end) to eliminate
-- per-keystroke disk I/O and file-lock contention.

local M = {}

local loaded = false
local stats_path = nil
local records = {}
local en_counts = {}
local dirty_commits = 0
local last_save_time = 0

local MAX_RECORDS = 5000
local SAVE_COMMIT_THRESHOLD = 10
local SAVE_INTERVAL_SEC = 15

local function resolve_stats_path()
  if stats_path then
    return stats_path
  end
  local dir = nil
  if rime_api and type(rime_api.get_user_data_dir) == "function" then
    local ok, d = pcall(rime_api.get_user_data_dir)
    if ok and d and d ~= "" then
      dir = d
    end
  end
  if not dir or dir == "" then
    local appdata = os.getenv("APPDATA")
    if appdata and appdata ~= "" then
      dir = appdata .. "\\Rime"
    end
  end
  if dir and dir ~= "" then
    stats_path = dir .. "\\cangjie_stats.tsv"
  end
  return stats_path
end

local function is_cjk_text(text)
  if not text or text == "" then
    return false
  end
  local has_cjk = false
  pcall(function()
    for _, cp in utf8.codes(text) do
      if (cp >= 0x3400 and cp <= 0x4DBF)
        or (cp >= 0x4E00 and cp <= 0x9FFF)
        or (cp >= 0xF900 and cp <= 0xFAFF) then
        has_cjk = true
        return
      end
    end
  end)
  return has_cjk
end

local function sanitize_field(s)
  if not s or s == "" then
    return "-"
  end
  return (s:gsub("[\t\r\n]", " "))
end

function M.ensure_loaded()
  if loaded then
    return
  end
  loaded = true
  last_save_time = os.time()
  local path = resolve_stats_path()
  if not path then
    return
  end
  pcall(function()
    local f = io.open(path, "r")
    if not f then
      return
    end
    for line in f:lines() do
      local src, key, word, cnt_str = line:match("^([^\t]+)\t([^\t]+)\t([^\t]+)\t(%d+)$")
      if src and key and word and cnt_str then
        local cnt = tonumber(cnt_str) or 0
        if cnt > 0 then
          local rk = src .. "\t" .. key .. "\t" .. word
          records[rk] = { src, key, word, cnt }
          if src == "en" then
            if not en_counts[key] then
              en_counts[key] = {}
            end
            en_counts[key][word] = cnt
          end
        end
      end
    end
    f:close()
  end)
end

function M.save()
  local path = resolve_stats_path()
  if not path then
    return
  end
  pcall(function()
    local list = {}
    for _, rec in pairs(records) do
      list[#list + 1] = rec
    end
    table.sort(list, function(a, b)
      if a[4] ~= b[4] then
        return a[4] > b[4]
      end
      if a[1] ~= b[1] then
        return a[1] < b[1]
      end
      if a[2] ~= b[2] then
        return a[2] < b[2]
      end
      return a[3] < b[3]
    end)

    local limit = math.min(#list, MAX_RECORDS)
    local tmp_path = path .. ".tmp"
    local f = io.open(tmp_path, "wb")
    if not f then
      return
    end
    f:write("source\tkey\tword\tcount\n")
    for i = 1, limit do
      local r = list[i]
      f:write(r[1], "\t", r[2], "\t", r[3], "\t", tostring(r[4]), "\n")
    end
    f:close()

    os.remove(path)
    local ok = os.rename(tmp_path, path)
    if not ok then
      local f2 = io.open(path, "wb")
      if f2 then
        f2:write("source\tkey\tword\tcount\n")
        for i = 1, limit do
          local r = list[i]
          f2:write(r[1], "\t", r[2], "\t", r[3], "\t", tostring(r[4]), "\n")
        end
        f2:close()
      end
      os.remove(tmp_path)
    end
    dirty_commits = 0
    last_save_time = os.time()
  end)
end

function M.flush()
  if dirty_commits > 0 then
    M.save()
  end
end

function M.record(source, key, word)
  M.ensure_loaded()
  if not word or word == "" or not is_cjk_text(word) then
    return
  end
  local src = sanitize_field(source)
  local k = sanitize_field(key):lower()
  local w = sanitize_field(word)
  local rk = src .. "\t" .. k .. "\t" .. w

  local rec = records[rk]
  if rec then
    rec[4] = rec[4] + 1
  else
    rec = { src, k, w, 1 }
    records[rk] = rec
  end

  if src == "en" and k ~= "-" then
    if not en_counts[k] then
      en_counts[k] = {}
    end
    en_counts[k][w] = rec[4]
  end

  dirty_commits = dirty_commits + 1
  local now = os.time()
  if dirty_commits >= SAVE_COMMIT_THRESHOLD or (now - last_save_time) >= SAVE_INTERVAL_SEC then
    M.save()
  end
end

function M.get_en_boost(key, word)
  M.ensure_loaded()
  if not key or key == "" or not word or word == "" then
    return 0
  end
  local by_key = en_counts[key:lower()]
  if not by_key then
    return 0
  end
  return by_key[word] or 0
end

local processor = {}

function processor.init(env)
  M.ensure_loaded()
  env.last_pick = nil
  local schema_id = ""
  if env and env.engine and env.engine.schema then
    schema_id = env.engine.schema.schema_id or ""
  end

  local ctx = env and env.engine and env.engine.context
  if not ctx then
    return
  end

  env.update_conn = ctx.update_notifier:connect(function(c)
    pcall(function()
      local cand = c:get_selected_candidate()
      if cand and cand.text and cand.text ~= "" then
        local genuine = cand:get_genuine()
        env.last_pick = {
          input = c.input or "",
          text = cand.text,
          comment = (genuine and genuine.comment) or cand.comment or "",
          ctype = (genuine and genuine.type) or cand.type or "",
        }
      end
    end)
  end)

  env.commit_conn = ctx.commit_notifier:connect(function(c)
    pcall(function()
      local committed = c:get_commit_text() or ""
      if committed == "" then
        env.last_pick = nil
        return
      end
      local clean_word = committed:gsub("（[^）]*）$", "")
      if not is_cjk_text(clean_word) then
        env.last_pick = nil
        return
      end

      local pick = env.last_pick
      local raw_input = (pick and pick.input) or c.input or ""
      local ctype = (pick and pick.ctype) or ""
      local comment = (pick and pick.comment) or ""

      local source = "cj"
      local key = raw_input:gsub("^`", ""):lower()

      if ctype == "prediction" then
        source = "pred"
        key = "-"
      elseif schema_id == "en_zh_cangjie"
        or raw_input:sub(1, 1) == "`"
        or comment:find("〔", 1, true) ~= nil then
        source = "en"
      end

      if key == "" then
        key = "-"
      end

      M.record(source, key, clean_word)
      env.last_pick = nil
    end)
  end)
end

function processor.func(key, env)
  return 2
end

function processor.fini(env)
  M.flush()
  if env.update_conn then
    pcall(function() env.update_conn:disconnect() end)
    env.update_conn = nil
  end
  if env.commit_conn then
    pcall(function() env.commit_conn:disconnect() end)
    env.commit_conn = nil
  end
  env.last_pick = nil
end

M.processor = processor

return M
