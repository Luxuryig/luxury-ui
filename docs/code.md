# Write a widget in code

With the **Code** part you draw everything yourself: a clock nobody else has, a small game, a page of numbers from a website. It's written in Lua, which is one of the easiest languages to start with. You need version 0.4.3 or newer.

## Start

1. Open **Layout** and add **Code** to a widget.
2. Pick what to start from, like a clock or a counter, and press **Start a new file**. It opens in Notepad. Any other editor works too.
3. Change something and save. The widget changes by itself.

If there is a mistake, the widget shows the line and what is wrong.

This is the smallest widget there is:

```lua
widget { width = 260, height = 120 }

function draw(c)
  c:text("Hello", c.w / 2, c.h / 2, { size = 32, align = "center", middle = true })
end
```

`widget` says how big your drawing is. `draw` runs every time the widget is drawn again. Everything starts at the top left, so `0, 0` is that corner. If you make the widget bigger on the Change it page, your drawing grows with it.

## Example: a clock

```lua
widget { width = 240, height = 240, every = 1 }

function draw(c)
  local t = now()
  local seconds = t.second / 60
  local minutes = (t.minute + seconds) / 60
  local hours = (t.hour % 12 + minutes) / 12

  c:arc(120, 120, 108, 0, 1, { color = "text 0.12", line = 6 })
  c:arc(120, 120, 108, 0, seconds, { color = "gradient", line = 6 })

  c:turn(hours, 120, 120, function()
    c:rect(116, 66, 8, 58, { color = "text", round = 4 })
  end)
  c:turn(minutes, 120, 120, function()
    c:rect(117.5, 38, 5, 86, { color = "accent", round = 2.5 })
  end)
  c:circle(120, 120, 7, "text")
end
```

`every = 1` draws it once a second. Turns go from 0 to 1, clockwise from the top, so `0.25` points right.

## Example: a counter you can click

```lua
widget { width = 220, height = 120, every = 60 }

local count = saved.get("count") or 0

function draw(c)
  c:text(count, 110, 50, { size = 56, weight = "bold", align = "center", middle = true, numbers = true })
  c:text("glasses of water", 110, 94, { size = 14, color = "muted", align = "center" })
end

function click(x, y)
  count = count + 1
  saved.set("count", count)
end
```

`saved` remembers things after a restart. Clicks only land where something is drawn.

## Example: the song that is playing

```lua
widget { width = 320, height = 96, every = 1, uses = { "music" } }

function draw(c)
  c:picture("cover", 0, 8, 80, 80, { round = 14 })
  c:text(music.title, 96, 18, { size = 17, weight = "semibold" })
  c:text(music.artist, 96, 44, { size = 13, color = "muted" })
  if music.length > 0 then
    c:rect(96, 76, 220, 4, { color = "text 0.15", round = 2 })
    c:rect(96, 76, 220 * music.at() / music.length, 4, { color = "accent", round = 2 })
  end
end

function click(x, y)
  if x < 80 then music.toggle() else music.next() end
end
```

Anything from the PC has to be named in `uses` first.

## Example: something from a website

```lua
widget { width = 260, height = 90, every = 60, sites = { "api.example.com" } }

local price = "..."

local function load()
  http.get("https://api.example.com/price.json", function(body, problem)
    local found = body and json.read(body)
    price = found and found.price or problem or "No answer"
  end)
end

load()
timer(600, load)

function draw(c)
  c:text("Price", 0, 0, { size = 14, color = "muted" })
  c:text(price, 0, 24, { size = 36, weight = "semibold" })
end
```

`api.example.com` stands for the website you want. Luxury UI asks you once before the widget goes online. Write `widget { }` once, at the top. The websites can't change while it runs.

## What goes in widget

| Name | What it does |
|---|---|
| `width`, `height` | The size of your drawing, 16 to 2000 |
| `every` | Seconds between drawings. 1 if you leave it out, 0 for smooth motion |
| `uses` | What it reads from the PC |
| `sites` | The websites it can reach |
| `city` | The city for the weather |

Use `every = 0` only when something really moves. It takes the most work.

## Drawing

| Write | Draws |
|---|---|
| `c:rect(x, y, width, height, look)` | A box |
| `c:circle(x, y, radius, look)` | A circle around that point |
| `c:arc(x, y, radius, from, to, look)` | A part of a ring, from 0 to 1 |
| `c:line(x1, y1, x2, y2, look)` | A line |
| `c:path({ x1, y1, x2, y2, ... }, look)` | A line through many points, or a shape |
| `c:text(text, x, y, look)` | Text |
| `c:picture("cat.png", x, y, width, height, look)` | A PNG or JPG from the same folder. `"cover"` is the song's cover |
| `c:shadow(x, y, width, height, look)` | A soft shadow |
| `c:turn(by, x, y, function)` | Turns what you draw inside it. Text and pictures move along but stay upright |
| `c:clip(x, y, width, height, function)` | Cuts off what goes over the edge |
| `c:fade(amount, function)` | Makes what you draw inside it see-through |

`c.w` and `c.h` are the size of your drawing. `c:measure(text, look)` gives the width and height a text will have.

`look` is a list in `{ }`, or only a colour. You can leave it out.

| Name | Works on | What it does |
|---|---|---|
| `color` | all but pictures | See below |
| `line` | boxes, circles, arcs, lines, paths | Draws the outline, this thick |
| `round` | boxes, pictures, shadows | Round corners |
| `fill`, `close`, `smooth` | paths | `true` fills it, joins the ends or makes it curved |
| `size`, `weight` | text | `weight` is `light`, `regular`, `semibold` or `bold` |
| `align`, `middle` | text | `left`, `center` or `right`, and `middle = true` to centre it up and down |
| `font`, `numbers` | text | Another font, or `numbers = true` for the setup's number font |
| `width`, `spacing` | text | Where a line breaks, and space between letters |
| `alpha`, `part` | pictures | How strong it is, and which part to show, like `{ 0, 0, 0.5, 1 }` for the left half |
| `blur`, `down` | shadows | How soft and how far down |

## Colours

- `text`, `muted`, `accent`, `accent2` and `surface` follow the setup, so your widget fits everybody.
- `white`, `black`, `#F08CA6` and `#F08CA680` always stay the same.
- `"accent 0.5"` is half see-through.
- `"gradient"` goes from accent to accent2. Your own is `{ "accent", "#FFFFFF", angle = 90 }`.

## What it can read

Put the first word in `uses`.

| In `uses` | You get |
|---|---|
| `music` | `title` `artist` `playing` `length` `at()`, and `toggle()` `next()` `back()` |
| `volume` | `level` from 0 to 1, `muted`, and `set(0.5)` `mute()` |
| `sound` | `playing`, and `levels`, a list of 72 numbers from 0 to 1 |
| `battery` | `there` `level` `charging` |
| `pc` | `cpu` `memory` `memory_used` `memory_total` `disk` `disk_free` `download` `upload` `online` |
| `gpu` | `load` from 0 to 1 and `heat` in °C, or 0 when the card doesn't say |
| `weather` | `ready` `place` `degrees` `code` `daylight`, and `days` with `name` `label` `code` `high` `low`. `name` is always `Mon` to `Sun`, `label` is in the language of the desktop |
| `mouse` | `x` `y` `inside` |

So with `uses = { "pc" }` you can write `pc.cpu`. Levels, `cpu`, `memory` and `disk` go from 0 to 1. `memory_used`, `memory_total` and `disk_free` are in GB, `download` and `upload` in bytes a second, and song times in seconds.

Things that change something, like `music.next()`, only work inside `click` and `wheel`.

## When something happens

| Function | When |
|---|---|
| `click(x, y)` | You clicked it |
| `down(x, y)` and `up(x, y)` | The button goes down or up |
| `move(x, y)` | The mouse moves over it |
| `wheel(by)` | You scroll on it |

## Also there

- `now()` gives `year` `month` `day` `hour` `minute` `second` `ms` and `weekday`, where Monday is 1.
- `date("dddd, d MMMM")` writes the date in words.
- `elapsed()` is the number of seconds since the widget started.
- `timer(5, function)` runs something every 5 seconds.
- `saved.get(name)` and `saved.set(name, value)` keep numbers, text and yes or no.
- `http.get(address, function)` loads a page from a website in `sites`, and `json.read(text)` reads it.
- `open(address)` opens a page from a website in `sites`. It only works inside `click`.
- `print(anything)` shows up under the part on the Change it page. Good for finding mistakes.
- `math`, `string`, `table` and the other usual Lua tools. It's Luau, so `count += 1` works too.

## What it can't do

- Open your files, start programs or see what you type.
- Go to a website that isn't in `sites`, or to something in your own network.
- Slow down your desktop. Code that takes too long or uses too much memory is stopped.

## Share it

Click the widget and press **Copy code**. Your code and its pictures go along, up to 40 KB of pictures. Anybody who adds it sees what it reads and which websites it uses, and has to allow it first.

Everyone can read the code you share, so keep passwords and keys out of it.

To show it to everyone, put it in the gallery on the website.

The code runs on [Luau](https://luau.org), made by Roblox. [Licences](../assets/Licences.txt)
