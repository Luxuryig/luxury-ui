widget { width = 360, height = 120, every = 0.05, uses = { "sound" } }

function draw(c)
  local count = 36
  for i = 1, count do
    local level = (sound.levels[i * 2 - 1] + sound.levels[i * 2]) / 2
    local height = math.max(4, level * 110)
    c:rect((i - 1) * 10 + 2, 60 - height / 2, 6, height, { color = "gradient", round = 3 })
  end
end
