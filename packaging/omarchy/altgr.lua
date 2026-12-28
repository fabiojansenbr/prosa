-- Opt in from Prosa's shortcuts.lua on Omarchy with the Brazilian layout:
-- dofile("/usr/share/prosa/omarchy/altgr.lua")(180)
-- Leave the keyboard's repeat delay and all other bindings alone.
return function(delay)
  local key = "ISO_Level3_Shift"
  if not (o and o.bind_hold and hl.timer and hl.is_key_down) then return end
  local native_delay = hl.get_config("input.repeat_delay")
  if type(delay) ~= "number" or delay < 100 or not native_delay or delay >= native_delay then return end

  local pending, started
  local function start()
    if started ~= false then return end
    started = true
    hl.exec_cmd("omarchy-dictation start")
  end
  local function press()
    if pending or started then return end
    started = false
    -- Subscribe only while deciding whether this is a chord. Only new key presses
    -- cancel the early start. Ignore releases and autorepeat.
    local chord = false
    local events = hl.on("input.keyboard.key", function(_, _, state)
      if state == 1 then chord = true end
    end)
    pending = events
    hl.timer(function()
      if pending ~= events then return end
      events:remove()
      pending = nil
      if chord or not hl.is_key_down(key) then return end
      start()
    end, { timeout = delay, type = "oneshot" })
  end

  local function release()
    if pending then pending:remove() end
    pending = nil
    -- On reload bind_hold can also deliver a release from the previous config.
    if started ~= false then hl.exec_cmd("omarchy-dictation stop") end
    started = nil
  end

  hl.unbind(key)
  o.bind_hold(key, "Prosa: hold AltGr to dictate", press, "Prosa: finish on release", release,
    { non_consuming = true, ignore_mods = true })
  -- Preserve Hyprland's native long press if the early timer missed this hold.
  hl.bind(key, start, {
    long_press = true, ignore_mods = true, non_consuming = true, transparent = true,
    description = "Prosa: native AltGr fallback",
  })
  hl.layer_rule({ match = { namespace = "^prosa-faixa$" }, no_anim = true, animation = "none" })
end
