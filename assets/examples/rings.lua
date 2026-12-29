widget { width = 300, height = 130, every = 2, uses = { "pc" } }

local function ring(c, x, name, level)
  c:arc(x, 50, 38, 0, 1, { color = "text 0.12", line = 7 })
  if level > 0.01 then
    c:arc(x, 50, 38, 0, level, { color = "gradient", line = 7 })
  end
  c:text(math.floor(level * 100 + 0.5) .. "%", x, 50, { size = 17, weight = "semibold", align = "center", middle = true, numbers = true })
  c:text(name, x, 104, { size = 13, color = "muted", align = "center" })
end

function draw(c)
  ring(c, 50, "Processor", pc.cpu)
  ring(c, 150, "Memory", pc.memory)
  ring(c, 250, "Disk", pc.disk)
end
