widget { width = 220, height = 130, every = 60 }

local goal = 8
local today = date("yyyy-MM-dd")
local count = saved.get("day") == today and saved.get("count") or 0

local function keep(n)
  today = date("yyyy-MM-dd")
  count = math.max(0, n)
  saved.set("day", today)
  saved.set("count", count)
end

function draw(c)
  if date("yyyy-MM-dd") ~= today then
    count = 0
  end
  c:text(count, 110, 44, { size = 52, weight = "bold", align = "center", middle = true, numbers = true })
  c:text("glasses of water", 110, 78, { size = 14, color = "muted", align = "center" })
  c:rect(20, 112, 180, 6, { color = "text 0.12", round = 3 })
  c:rect(20, 112, 180 * math.min(count / goal, 1), 6, { color = "gradient", round = 3 })
end

function click(x, y)
  keep(count + 1)
end

function wheel(by)
  keep(count + (by > 0 and 1 or -1))
end
