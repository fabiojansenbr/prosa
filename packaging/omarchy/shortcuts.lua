-- Prosa shortcuts. Omarchy loads ~/.config/prosa/shortcuts.lua when Prosa is the selected
-- backend; it already binds Right Alt and Alt+Space to dictation.
-- This file is yours. Prosa only rewrites the five lines below, when you change a shortcut in
-- Settings or click the button that saves the shortcuts to Hyprland.
local dictate = {}
local ask = { "ALT + SHIFT + SPACE" }
local translate = { "ALT + CTRL + SPACE" }
local assistant = {}
local cancel = { "Escape" }

-- Ctrl+Space is also the prefix of tmux and Herdr: with a terminal in focus, it stays with the
-- terminal. To use it for Prosa there too, replace the body with "return false".
local function in_terminal()
  local window = hl.get_active_window()
  if not window then return false end
  for _, tag in ipairs(window.tags or {}) do
    if tag:gsub("%*$", "") == "terminal" then return true end
  end
  local class = (window.class or ""):lower()
  for _, name in ipairs({ "foot", "kitty", "alacritty", "ghostty", "wezterm", "konsole" }) do
    if class:find(name, 1, true) then return true end
  end
  return false
end

local function bind(keys, command, description)
  local binds = {}
  for _, key in ipairs(keys) do
    local action, options = hl.dsp.exec_cmd(command), { description = description }
    if key:match("_[LR]$") then
      -- Modifiers only, such as Ctrl+Shift: fires on release, and only if no other key came in
      -- between, so Ctrl+Shift+V still belongs to the program. Without ignore_mods, releasing
      -- first the key that was pressed first would not count.
      options.release, options.non_consuming, options.ignore_mods = true, true, true
    elseif key == "CTRL + SPACE" then
      action = function()
        if in_terminal() then return { pass_event = true } end
        hl.exec_cmd(command)
      end
    end
    binds[#binds + 1] = hl.bind(key, action, options)
  end
  return binds
end
-- The names shown in the list of shortcuts follow the system language.
local tag = os.getenv("LC_ALL") or os.getenv("LC_MESSAGES") or os.getenv("LANG") or ""
local names = ({
  pt = { "ditar", "perguntar", "traduzir", "cancelar" },
  es = { "dictar", "preguntar", "traducir", "cancelar" },
})[tag:sub(1, 2)] or { "dictate", "ask", "translate", "cancel" }
bind(dictate, "prosa toggle dictate", "Prosa: " .. names[1])
bind(ask, "prosa toggle ask", "Prosa: " .. names[2])
bind(assistant, "prosa assistant", "Prosa: Assistant")
bind(translate, "prosa toggle translate", "Prosa: " .. names[3])

-- Cancel belongs to Prosa only while its recording strip is on screen; otherwise the key goes
-- to the apps.
local cancels = bind(cancel, "prosa cancel", "Prosa: " .. names[4])
local visible = 0
local function update()
  for _, bound in ipairs(cancels) do bound:set_enabled(visible > 0) end
end
local function is_strip(layer)
  return layer ~= nil and layer.namespace == "prosa-faixa"
end

for _, layer in ipairs(hl.get_layers()) do
  if is_strip(layer) and layer.mapped then visible = visible + 1 end
end
update()

local function on_strip(change)
  return function(layer)
    if is_strip(layer) then
      visible = math.max(0, visible + change)
      update()
    end
  end
end
hl.on("layer.opened", on_strip(1))
hl.on("layer.closed", on_strip(-1))
