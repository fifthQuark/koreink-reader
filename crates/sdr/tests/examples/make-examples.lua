-- SPDX-License-Identifier: MIT OR Apache-2.0
-- Makes the files in this folder with KOReader's own frontend/dump.lua (run with LuaJIT from a KOReader
-- checkout: luajit make-examples.lua, after copying dump.lua beside it and changing the paths below).
-- Writes example metadata files exactly as KOReader's DocSettings does: dump(data, nil, true)
-- with koreader-base's orderedPairs, then "-- <path>\nreturn <data>\n".
package.preload["ffi/util"] = function()
  local util = {}
  local function gen(t)
    local idx = {}
    for k in pairs(t) do table.insert(idx, k) end
    table.sort(idx, function(a, b)
      if type(a) == type(b) then return a < b else return tostring(a) < tostring(b) end
    end)
    return idx
  end
  local function onext(t, state)
    local key
    if state == nil then t.__orderedIndex = gen(t); key = t.__orderedIndex[1]
    else for i = 1, #t.__orderedIndex do if t.__orderedIndex[i] == state then key = t.__orderedIndex[i+1] end end end
    if key then return key, t[key] end
    t.__orderedIndex = nil
  end
  function util.orderedPairs(t) return onext, t, nil end
  return util
end
local dump = dofile("/tmp/sdrgen/dump.lua")
local function write(name, path, data)
  local f = io.open("/tmp/sdrgen/" .. name, "wb")
  f:write(table.concat({ "-- ", path, "\nreturn ", dump(data, nil, true), "\n" }))
  f:close()
end
write("metadata.epub.lua", "/mnt/onboard/Books/The Harbor Clock.sdr/metadata.epub.lua", {
  annotations = {
    { chapter = "The Night Watch", datetime = "2026-12-20 21:14:03", drawer = "lighten", color = "yellow",
      page = "/body/DocFragment[3]/body/p[2]/text().0", pos0 = "/body/DocFragment[3]/body/p[2]/text().0",
      pos1 = "/body/DocFragment[3]/body/p[2]/text().57", pageno = 87,
      text = "The clock over the harbor office had been wrong for eleven years" },
    { chapter = "The Night Watch", datetime = "2026-12-20 21:20:41", page = "/body/DocFragment[3]/body/p[9]/text().0", pageno = 88,
      text = "in the page 88" },
    { chapter = "Tide", datetime = "2026-12-21 08:02:00", datetime_updated = "2026-12-21 08:05:10", drawer = "underscore",
      note = "Line one\nLine two with \"quotes\" and a \\ backslash\r\nTab:\tend\0x", page = "/body/DocFragment[5]/body/p[1]/text().3",
      pos0 = "/body/DocFragment[5]/body/p[1]/text().3", pos1 = "/body/DocFragment[5]/body/p[1]/text().9", pageno = 112,
      text = "日本語のテキスト and עברית" },
  },
  annotations_externally_modified = true,
  bookmarks_sorted_20220106 = true,
  cre_dom_version = 20240114,
  doc_pages = 240,
  doc_props = { authors = "R. Lane", description = "", identifiers = "uuid:1234", keywords = "", language = "en",
    pages = 0, series = "", series_index = 0, title = "The Harbor Clock" },
  font_face = "Literata",
  font_size = 22,
  hyph_alg = "@algorithmic",
  last_xpointer = "/body/DocFragment[3]/body/p[2]/text().0",
  partial_md5_checksum = "b3fb8f4f8448160365087d6ca05c7fa2",
  percent_finished = 0.3625,
  copt_line_spacing = 100,
  stats = { authors = "R. Lane", highlights = 2, language = "en", notes = 1, pages = 240, series = "N/A", title = "The Harbor Clock" },
  summary = { modified = "2026-12-21", status = "reading" },
  ["array"] = { [1] = "one", [2] = "two", [10] = "ten", [0.5] = "half" },
  numbers = { 1e15, 123456789012345678, -0.0, 1/3, 2^53, 1e-7, 100, -42, 3.25e-300 },
  control = "\1\2\31\127 then 9: \0019 end",
})
write("mixed.lua", "/x/mixed.sdr/metadata.epub.lua", { [1] = "one", [2] = "two", [10] = "ten", ["1x"] = "string key", [0.5] = "half", [true] = "yes" })
write("empty.lua", "/x/y.sdr/metadata.pdf.lua", {})
