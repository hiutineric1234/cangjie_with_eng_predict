-- lua/cangjie_hint.lua
-- Annotates single- and multi-character Traditional Chinese candidates
-- with their per-character Cangjie code (radicals + optional QWERTY keys),
-- e.g. 蘋果 -> 〔廿卜竹金 田木 | TYHC WD〕.
-- Supports both backtick lookup (`apple) and inline English prediction (apple)
-- while keeping normal Cangjie input (a=日, oiar=倉, app=昆) clean.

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

    for cand in input:iter() do
      local genuine = cand:get_genuine()
      local old = (genuine and genuine.comment) or ""
      local is_inline_en = (old:sub(1, 4) == "[EN]")

      if is_inline_en then
        old = old:sub(5)
      end

      -- Keep 1-letter Cangjie input (e.g. a=日) pure Cangjie with zero English noise
      if is_inline_en and #ctx_input < 2 and not is_en_lookup then
        -- skip
      else
        local is_exact_en = (#ctx_input >= 2)
          and (not is_en_lookup)
          and (old == "")
          and env.cj_rev
          and (not is_cangjie_match(env.cj_rev, env.char_cache, cand.text, ctx_input))

        local should_annotate = (not only_en_lookup) or is_en_lookup or is_inline_en or is_exact_en

        if should_annotate and env.cj_rev then
          local rads, keys = lookup_word_cangjie(env.cj_rev, env.char_cache, cand.text)
          if rads and rads ~= "" then
            local code_display = show_keys and (rads .. " | " .. keys) or rads
            local prefix = (old:sub(1, 1) == "~") and (old .. " ") or ""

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
              yield(new_cand)
            else
              genuine.comment = prefix .. "〔" .. code_display .. "〕"
              yield(cand)
            end
          else
            if is_inline_en then
              genuine.comment = old
            end
            yield(cand)
          end
        else
          if is_inline_en then
            genuine.comment = old
          end
          yield(cand)
        end
      end
    end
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
