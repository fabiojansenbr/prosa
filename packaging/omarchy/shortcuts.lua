-- Atalhos do Prosa. O Omarchy carrega ~/.config/prosa/shortcuts.lua quando o Prosa é o
-- backend escolhido; ditar com Alt direito e Alt+Espaço já é ligado por ele.
-- Este arquivo é seu. O Prosa só reescreve as quatro linhas abaixo, quando você muda um atalho
-- em Ajustes ou clica em Gravar atalhos no Hyprland.
local dictate = {}
local ask = { "ALT + SHIFT + SPACE" }
local translate = { "ALT + CTRL + SPACE" }
local cancel = { "Escape" }

-- O Ctrl+Espaço também é o prefixo do tmux e do Herdr: com um terminal em foco, ele fica com o
-- terminal. Para usá-lo no Prosa também ali, troque o corpo por "return false".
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
      -- Só modificadores, como Ctrl+Shift: vale ao soltar, e só se nenhuma outra tecla entrou
      -- no meio. Assim Ctrl+Shift+V continua sendo do programa. Sem ignore_mods, soltar primeiro
      -- a tecla que foi apertada primeiro não contaria.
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
bind(dictate, "prosa toggle ditar", "Prosa: ditar")
bind(ask, "prosa toggle perguntar", "Prosa: perguntar")
bind(translate, "prosa toggle traduzir", "Prosa: traduzir")

-- Cancelar só é do Prosa enquanto a faixa de gravação está na tela; fora disso a tecla
-- segue para os apps.
local cancels = bind(cancel, "prosa cancel", "Prosa: cancelar")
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
