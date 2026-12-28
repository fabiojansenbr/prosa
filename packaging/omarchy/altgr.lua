-- Opt in from Prosa's shortcuts.lua on Omarchy with the Brazilian layout:
-- dofile("/usr/share/prosa/omarchy/altgr.lua")(180)
-- Leave the keyboard's repeat delay and all other bindings alone.
return function(delay)
  local key = "ISO_Level3_Shift"
  if not (o and o.bind_hold and hl.timer and hl.is_key_down) then return end
  assert(type(delay) == "number" and delay >= 100 and delay <= 1000)

  local pending, started
  local function press()
    if pending or started then return end
    started = false
    -- Subscribe only while deciding whether this is a chord. Any intervening
    -- keyboard event cancels the hold. We don't need the key or its value.
    local chord = false
    local events = hl.on("input.keyboard.key", function() chord = true end)
    pending = events
    hl.timer(function()
      if pending ~= events then return end
      events:remove()
      pending = nil
      if chord or not hl.is_key_down(key) then return end
      started = true
      hl.exec_cmd("omarchy-dictation start")
    end, { timeout = delay, type = "oneshot" })
  end

  local function release()
    if pending then pending:remove() end
    pending = nil
    -- On reload bind_hold can also deliver a release from the previous config.
    if started ~= false then hl.exec_cmd("omarchy-dictation stop") end
    started = false
  end

  hl.unbind(key)
  o.bind_hold(key, "Prosa: hold AltGr to dictate", press, "Prosa: finish on release", release,
    { non_consuming = true, ignore_mods = true })
  hl.layer_rule({ match = { namespace = "^prosa-faixa$" }, no_anim = true, animation = "none" })
end
