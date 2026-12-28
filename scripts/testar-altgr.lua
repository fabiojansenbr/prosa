-- Execute com "lua scripts/testar-altgr.lua" na raiz do projeto.
-- Simula o Hyprland sem abrir o microfone nem registrar atalhos no teclado real.
local press, release, native, event, timer
local down, starts, stops = true, 0, 0
o = {
  bind_hold = function(key, _, on_press, _, on_release, options)
    assert(key == "ISO_Level3_Shift" and options.non_consuming)
    press, release = on_press, on_release
  end,
}
hl = {
  get_config = function(name) assert(name == "input.repeat_delay"); return 452 end,
  unbind = function(key) assert(key == "ISO_Level3_Shift") end,
  layer_rule = function() end,
  is_key_down = function() return down end,
  bind = function(_, action, options)
    assert(options.long_press and options.transparent and options.non_consuming)
    native = action
  end,
  on = function(name, handler)
    assert(name == "input.keyboard.key" and not event)
    event = handler
    return { remove = function() assert(event == handler); event = nil end }
  end,
  timer = function(callback, opts)
    assert(opts.timeout == 180 and opts.type == "oneshot")
    timer = callback
  end,
  exec_cmd = function(cmd)
    if cmd == "omarchy-dictation start" then starts = starts + 1
    elseif cmd == "omarchy-dictation stop" then stops = stops + 1
    else error(cmd) end
  end,
}

local setup = dofile("packaging/omarchy/altgr.lua")
setup(500)
assert(not press)
setup(180)

-- Toque breve e AltGr + símbolo não iniciam o ditado.
press()
release()
local stale = timer
press()
stale()
event(11, 0, 1)
timer()
release()
assert(starts == 0 and stops == 0 and not event)

-- Soltar Shift não invalida o AltGr. O disparo nativo não duplica a gravação.
press()
event(50, 0, 0)
timer()
assert(starts == 1)
native()
release()
assert(starts == 1 and stops == 1 and not event)

-- Se o temporizador não confirmar a tecla, o evento nativo ainda funciona.
down = false
press()
timer()
assert(starts == 1)
native()
release()
assert(starts == 2 and stops == 2 and not event)
