-- lua/cangjie_hint.lua
-- Annotates single- and multi-character Traditional Chinese candidates
-- with their per-character Cangjie code (radicals + optional QWERTY keys),
-- e.g. 蘋果 -> 〔廿卜竹金 田木 | TYHC WD〕.
--
-- Also enforces clean 3-tier ordering on the first 40 candidates:
--   1. Exact Cangjie matches (oiar -> 倉, onf -> 你, can -> 鍆)
--   2. Exact English matches (go -> 去, do -> 做, can -> 可以, apple -> 蘋果)
--   3. English prefix completions (~le, ~inc, etc.)
-- while keeping 1-letter Cangjie input (a=日, b=月...) pure Cangjie.

local RADICALS = {
  a = "日", b = "月", c = "金", d = "木", e = "水",
  f = "火", g = "土", h = "竹", i = "戈", j = "十",
  k = "大", l = "中", m = "一", n = "弓", o = "人",
  p = "心", q = "手", r = "口", s = "尸", t = "廿",
  u = "山", v = "女", w = "田", x = "難", y = "卜",
  z = "重",
}

local function code_to_radicals(code)
  local out = {}
  for i = 1, #code do
    local ch = code:sub(i, i):lower()
    out[#out + 1] = RADICALS[ch] or ch
  end
  return table.concat(out)
end

local function lookup_char_cached(rev, cache, ch)
  local entry = cache[ch]
  if entry ~= nil then
    return entry
  end
  local ok, raw = pcall(rev.lookup, rev, ch)
  if ok and raw and raw ~= "" then
    local first_code = raw:match("^%S+")
    if first_code and first_code ~= "" then
      entry = { code_to_radicals(first_code), first_code:upper(), raw:lower() }
      cache[ch] = entry
      return entry
    end
  end
  cache[ch] = false
  return false
end

local function is_cangjie_match(rev, cache, text, input_code)
  if not rev or not text or text == "" or not input_code or input_code == "" then
    return false
  end
  local char_count = 0
  local single_ch = nil
  local ok = pcall(function()
    for _, cp in utf8.codes(text) do
      char_count = char_count + 1
      if char_count > 1 then
        return
      end
      single_ch = utf8.char(cp)
    end
  end)
  if not ok or char_count ~= 1 or not single_ch then
    return false
  end
  local entry = lookup_char_cached(rev, cache, single_ch)
  if not entry or not entry[3] then
    return false
  end
  local target = input_code:lower()
  for code in entry[3]:gmatch("%S+") do
    if code == target then
      return true
    end
  end
  return false
end

local function lookup_word_cangjie(rev, cache, text)
  if not rev or not text or text == "" then
    return nil, nil
  end
  local rad_parts = {}
  local key_parts = {}
  local found_any = false
  local ok = pcall(function()
    for _, cp in utf8.codes(text) do
      local ch = utf8.char(cp)
      local entry = lookup_char_cached(rev, cache, ch)
      if entry then
        rad_parts[#rad_parts + 1] = entry[1]
        key_parts[#key_parts + 1] = entry[2]
        found_any = true
      end
    end
  end)
  if not ok or not found_any then
    return nil, nil
  end
  return table.concat(rad_parts, " "), table.concat(key_parts, " ")
end

local function process_candidate(cand, env, ctx_input, is_en_lookup, only_en_lookup, show_keys, commit_with_code)
  local genuine = cand:get_genuine()
  local old = (genuine and genuine.comment) or ""
  local is_inline_en = (old:sub(1, 4) == "[EN]")

  if is_inline_en then
    old = old:sub(5)
  end

  -- Keep 1-letter Cangjie input (e.g. a=日) pure Cangjie with zero English noise
  if is_inline_en and #ctx_input < 2 and not is_en_lookup then
    return nil, -1
  end

  local is_prediction = (genuine and genuine.type == "prediction")

  local is_cj_exact = (not is_en_lookup)
    and (not is_inline_en)
    and (not is_prediction)
    and (old == "")
    and env.cj_rev
    and is_cangjie_match(env.cj_rev, env.char_cache, cand.text, ctx_input)

  local is_exact_en = (#ctx_input >= 2)
    and (not is_en_lookup)
    and (not is_prediction)
    and (old == "")
    and env.cj_rev
    and (not is_cj_exact)

  local should_annotate = (not only_en_lookup) or is_en_lookup or is_inline_en or is_exact_en or is_prediction
  local out_cand = cand

  if should_annotate and env.cj_rev then
    local rads, keys = lookup_word_cangjie(env.cj_rev, env.char_cache, cand.text)
    if rads and rads ~= "" then
      local code_display = show_keys and (rads .. " | " .. keys) or rads
      local prefix = (show_keys and old:sub(1, 1) == "~") and (old .. " ") or ""

      if commit_with_code then
        local new_text = cand.text .. "（" .. code_display .. "）"
        local new_cand = Candidate(
          genuine.type or "en_cj",
          cand.start,
          cand._end,
          new_text,
          prefix .. "〔含倉頡碼〕"
        )
        new_cand.quality = cand.quality
        out_cand = new_cand
      else
        genuine.comment = prefix .. "〔" .. code_display .. "〕"
      end
    elseif is_inline_en then
      genuine.comment = show_keys and old or ""
    end
  elseif is_inline_en then
    genuine.comment = show_keys and old or ""
  end

  -- Tier classification:
  -- 1 = Exact Cangjie match
  -- 2 = Exact English match (no '~' prefix completion)
  -- 3 = Prefix completions ('~' or other)
  local tier
  if is_cj_exact then
    tier = 1
  elseif old:sub(1, 1) == "~" then
    tier = 3
  else
    tier = 2
  end

  return out_cand, tier
end

local function make_filter(dict_name, only_en_lookup)
  local M = {}

  function M.init(env)
    env.char_cache = {}
    local ok, rev = pcall(ReverseLookup, dict_name)
    env.cj_rev = ok and rev or nil
  end

  function M.func(input, env)
    local ctx = env and env.engine and env.engine.context
    local ctx_input = (ctx and ctx.input) or ""
    local is_en_lookup = ctx_input:sub(1, 1) == "`"

    local show_keys = not (ctx and ctx:get_option("cangjie_radicals_only"))
    local commit_with_code = (ctx and ctx:get_option("commit_cangjie_code")) or false

    local bucket_cj = {}
    local bucket_en_exact = {}
    local bucket_en_comp = {}
    local buffered = 0
    local flushed = false
    local MAX_BUFFER = 20

    local function flush_buckets()
      if flushed then
        return
      end
      flushed = true
      for i = 1, #bucket_cj do
        yield(bucket_cj[i])
      end
      for i = 1, #bucket_en_exact do
        yield(bucket_en_exact[i])
      end
      for i = 1, #bucket_en_comp do
        yield(bucket_en_comp[i])
      end
    end

    for cand in input:iter() do
      local out_cand, tier = process_candidate(
        cand, env, ctx_input, is_en_lookup, only_en_lookup, show_keys, commit_with_code
      )
      if tier == -1 then
        -- On 1-letter input, once inline [EN] candidates start (after Cangjie), stop scanning immediately
        break
      end
      if out_cand then
        if not flushed then
          buffered = buffered + 1
          if tier == 1 then
            bucket_cj[#bucket_cj + 1] = out_cand
          elseif tier == 2 then
            bucket_en_exact[#bucket_en_exact + 1] = out_cand
          else
            bucket_en_comp[#bucket_en_comp + 1] = out_cand
          end
          if buffered >= MAX_BUFFER then
            flush_buckets()
          end
        else
          yield(out_cand)
        end
      end
    end

    flush_buckets()
  end

  function M.fini(env)
    env.cj_rev = nil
    env.char_cache = nil
  end

  return M
end

return {
  cangjie3_rev = make_filter("cangjie3_en", true),
  cangjie3_all = make_filter("cangjie3_en", false),
  cangjie5_rev = make_filter("cangjie5", true),
}
