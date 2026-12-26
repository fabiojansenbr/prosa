-- Prosa on Hyprland 0.57+ without Omarchy. In your ~/.config/hypr/hyprland.lua:
--   dofile("/usr/share/prosa/omarchy/hyprland.lua")
-- On Omarchy do not use this file: run omarchy-install-dictation-prosa.

-- "Alt_R" on keyboards without AltGr (us). On layouts with AltGr (br, es, us-intl) the key is
-- called "ISO_Level3_Shift": hold it alone for a moment to dictate; with another key it still
-- types the character.
local hold_key = "ALT + Alt_R"
local altgr = "ISO_Level3_Shift"

local function hold(key, options)
  local held = false
  options.ignore_mods = true
  options.description = "Prosa: dictate while held"
  hl.bind(key, function()
    held = true
    hl.exec_cmd("prosa start dictate")
  end, options)
  -- Without transparent and ignore_mods, releasing the key would go unnoticed after a click or
  -- another key.
  hl.bind(key, function()
    if held then
      held = false
      hl.exec_cmd("prosa stop dictate")
    end
  end, { release = true, transparent = true, ignore_mods = true, non_consuming = true, description = "Prosa: finish on release" })
end

hold(hold_key, {})
hold(altgr, { long_press = true, non_consuming = true })
hl.bind("ALT + SPACE", hl.dsp.exec_cmd("prosa toggle dictate"), { description = "Prosa: dictate" })

local home = os.getenv("XDG_CONFIG_HOME") or (os.getenv("HOME") .. "/.config")
local own = io.open(home .. "/prosa/shortcuts.lua", "r")
if own then own:close() end
dofile(own and home .. "/prosa/shortcuts.lua" or "/usr/share/prosa/omarchy/shortcuts.lua")

hl.on("hyprland.start", function()
  hl.exec_cmd("env PROSA_HIDDEN=1 prosa")
end)
