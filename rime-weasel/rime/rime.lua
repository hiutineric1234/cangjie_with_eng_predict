-- rime.lua
-- Registers Lua processors and filters for Cangjie + English-to-Chinese schemas.

local cj_hint = require("cangjie_hint")
local typing_stats = require("typing_stats")

cangjie3_hint_filter = cj_hint.cangjie3_rev
cangjie3_hint_all_filter = cj_hint.cangjie3_all
cangjie5_hint_filter = cj_hint.cangjie5_rev

typing_stats_processor = typing_stats.processor
