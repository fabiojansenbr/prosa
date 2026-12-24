-- Atalhos do Prosa. O Omarchy carrega ~/.config/prosa/shortcuts.lua quando o Prosa é o
-- backend escolhido; ditar com Alt direito e Alt+Espaço já é ligado por ele.
-- Este arquivo é seu. O Prosa só reescreve as quatro linhas abaixo, quando você pede em
-- Ajustes > Gravar atalhos no Hyprland.
local dictate = {}
local ask = { "ALT + SHIFT + SPACE" }
local translate = { "ALT + CTRL + SPACE" }
local cancel = { "Escape" }

local function bind(keys, command, description)
  local binds = {}
  for _, key in ipairs(keys) do
    binds[#binds + 1] = hl.bind(key, hl.dsp.exec_cmd(command), { description = description })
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
