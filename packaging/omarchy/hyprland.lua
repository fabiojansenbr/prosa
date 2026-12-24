-- Prosa no Hyprland 0.57+ sem Omarchy. No seu ~/.config/hypr/hyprland.lua:
--   dofile("/usr/share/prosa/omarchy/hyprland.lua")
-- No Omarchy não use este arquivo: rode omarchy-install-dictation-prosa.

-- "Alt_R" em teclados sem AltGr (us). Em layouts com AltGr (br, pt, us-intl) a tecla chama
-- "ISO_Level3_Shift": segure sozinha por um instante para ditar; com outra tecla ela
-- continua digitando o caractere.
local hold_key = "ALT + Alt_R"
local altgr = "ISO_Level3_Shift"

local function hold(key, options)
  local held = false
  options.ignore_mods = true
  options.description = "Prosa: ditar enquanto segura"
  hl.bind(key, function()
    held = true
    hl.exec_cmd("prosa start ditar")
  end, options)
  -- Sem transparent e ignore_mods, soltar a tecla passaria despercebido depois de um clique
  -- ou de outra tecla.
  hl.bind(key, function()
    if held then
      held = false
      hl.exec_cmd("prosa stop ditar")
    end
  end, { release = true, transparent = true, ignore_mods = true, non_consuming = true, description = "Prosa: concluir ao soltar" })
end

hold(hold_key, {})
hold(altgr, { long_press = true, non_consuming = true })
hl.bind("ALT + SPACE", hl.dsp.exec_cmd("prosa toggle ditar"), { description = "Prosa: ditar" })

local home = os.getenv("XDG_CONFIG_HOME") or (os.getenv("HOME") .. "/.config")
local own = io.open(home .. "/prosa/shortcuts.lua", "r")
if own then own:close() end
dofile(own and home .. "/prosa/shortcuts.lua" or "/usr/share/prosa/omarchy/shortcuts.lua")

hl.on("hyprland.start", function()
  hl.exec_cmd("env PROSA_HIDDEN=1 prosa")
end)
