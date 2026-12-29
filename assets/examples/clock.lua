widget { width = 240, height = 240, every = 1 }

function draw(c)
  local t = now()
  local seconds = t.second / 60
  local minutes = (t.minute + seconds) / 60
  local hours = (t.hour % 12 + minutes) / 12

  c:arc(120, 120, 108, 0, 1, { color = "text 0.12", line = 6 })
  c:arc(120, 120, 108, 0, seconds, { color = "gradient", line = 6 })

  for hour = 0, 11 do
    c:turn(hour / 12, 120, 120, function()
      c:circle(120, 30, hour % 3 == 0 and 3 or 1.5, "muted")
    end)
  end

  c:turn(hours, 120, 120, function()
    c:rect(116, 66, 8, 58, { color = "text", round = 4 })
  end)
  c:turn(minutes, 120, 120, function()
    c:rect(117.5, 42, 5, 82, { color = "accent", round = 2.5 })
  end)
  c:circle(120, 120, 7, "text")
end
