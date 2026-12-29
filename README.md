# Luxury UI

Your desktop, dressed properly. Bars, docks, widgets, a launcher, window tiling and wallpaper art for Windows 11, all from one small native program.

- **Studio** is where you design. It shows a live copy of your screen: click anything to change it, drag to move, pull the handles to resize.
- **The desktop** is what runs all day. It has no browser engine and no runtime inside, only what your setup needs.
- **The guard** watches the desktop. If it crashes or freezes, Windows is put back the way it was.

## What you can do

| | |
|---|---|
| Bars and docks | Any edge, any screen, full width or floating, auto-hide, least important parts step aside when space runs out, magnifying icons, window previews, virtual desktops, icons in your own colours, your own pictures or a whole icon pack |
| Widgets | 40 parts: clocks, the moon, PC details, world time, weather, media, visualizer, calendar, to-do list, system graphs, notes, photos, timers, shortcuts, folders that open into their newest files, recycle bin and more |
| Your own widget | A part you write in Lua: draw anything, react to clicks, read the song, weather or PC, and share it as a code. It can't open files or start programs, and asks before it goes online |
| Your own part | A part that shows a text file, with big numbers, bars and charts. Any script can feed it |
| Look | Two-colour gradients, blur, frosted glass, liquid glass that bends the wallpaper at its edges, digits made of glass, shadows, outlines, fonts, motion, per-surface style |
| Focus | Everything behind the window in use can fade darker |
| Colour | Ten palettes, Surprise me, colours that follow the wallpaper each time it changes, or an accent that follows the album art of what is playing |
| Wallpaper | Your own picture, a folder that takes turns, or generated art that follows your colours and, if you like, the time of day |
| Screen | Rounded corners on the screen itself, and hot corners that open the launcher, clear the desktop or lock the PC |
| Windows | Coloured borders, corner shape, four tiling layouts, snap shortcuts, light or dark mode |
| Dock | Icons grow under the mouse, bounce when an app starts, and can be dragged into a new order |
| Launcher | A list, a grid or every app on a full-screen page. Finds apps, open windows, sums, unit conversion, colour codes, emoji and signs (type `:heart`), the time in other cities, recent files, what you copied (if you switch it on), setups, web search and power, ranked by what you use |
| Depth effect | A clock can stand behind the hills or the skyline of a drawn wallpaper, and stays readable |
| Pop-ups | The volume keys, a new song and the charger show a small note in the style of your setup instead of the grey Windows one |
| Standby | One big clock over your wallpaper, with your music and the weather, when nobody uses the PC or when you ask. It moves a little every minute to protect the screen |
| Shortcuts | Your own keys to open an app, a file or a website, change setup, skip to the next wallpaper and more |
| Scenes | Switch setups by time, by app, or on battery |
| Sharing | A picture card of your setup, a code to paste in chat, or a `.luxe` file |

Coming from Seelen UI? One button copies your bar, dock, pinned apps, colours and wallpaper.

Twenty-six setups are included. You can take the colours from one, the layout from another and the wallpaper from a third.

## Install

Open `Luxury UI Setup.exe`. It puts the app in your own user folder, adds it to the Start menu and needs no administrator rights. Opening a newer setup later updates the app and keeps your setups.

To remove it, open Settings, Apps, Installed apps, and uninstall Luxury UI. Windows goes back to how it was, and you choose whether your setups stay.

The zip is the portable version: unpack it and open `luxury.exe`.

## Build

You need Rust 1.88 or newer with the MSVC toolchain.

```
cargo build --release
```

The result is a single file, `target/release/luxury.exe`. The same file is the installer when its name contains "setup". `package.ps1` builds it, writes `Luxury UI Setup.exe` to `dist`, and makes the portable zip with the restore shortcut and a short guide.

| Command | Does |
|---|---|
| `luxury.exe` | Opens Studio |
| `luxury.exe --guard` | Starts your setup, watched by the guard |
| `luxury.exe --restore` | Stops everything and restores Windows |
| `luxury.exe --recover` | Finishes a restore after a crash or power cut. Windows runs it once at sign-in when needed |
| `luxury.exe --uninstall` | Removes an installed copy. Add `--quiet` for no window |
| `"Luxury UI Setup.exe" --quiet` | Installs without a window |
| `luxury.exe --shots <folder> [group]` | Draws sample pictures to PNG without opening a window. Groups: `setups`, `parts`, `shell`, `studio`, `setup`, `site`, `codes`, `liquid`, `motion`. With `codes`, every `.txt` in the folder that holds a shared code becomes a picture |

## If something looks wrong

Press **Ctrl+Alt+Shift+R**. Everything stops and Windows goes back to normal. `Restore Windows.cmd` does the same with a double click.

Luxury UI never edits system files. Before it changes a setting it writes down the old value in `%LOCALAPPDATA%\LuxuryUI\restore.json`, and that file is what restoring reads. Windows it has tiled are noted next to it in `windows.json`, so they go back too unless you have moved them since.

## Updates

A new version is only used when it is signed with the key that belongs to the one built into the app, and when the file is exactly the one that was signed. It is put in place when Luxury UI starts, or while nobody uses the PC. If that fails, the version you have stays. If a new version keeps crashing, the one before it comes back.

## If the Start menu does nothing

Press **Fix the Start menu** on the This PC page. It restarts the Windows Start menu and search, and leaves your apps open.

## Privacy

No account and no telemetry. The network is used for three things. Once a day the app reads a small file on luxury-ui.com to see if there is a new version, and downloads it if there is. It sends nothing about you or your PC, and you can turn it off under This PC. The weather part asks [Open-Meteo](https://open-meteo.com) about the city you typed (type `auto` and [wttr.in](https://wttr.in) works out the city from your connection first). A web search from the launcher opens your browser.

With liquid glass on, a menu or the launcher takes one picture of the spot it opens on, to bend it at its edges. The full-screen launcher takes one of the whole screen, to blur it. These pictures stay in memory and are gone when the menu closes.

More in [docs](docs): [the first run](docs/first-run.md), [how it is built](docs/architecture.md), [what Windows allows](docs/windows.md), [the setup format](docs/setups.md), [your own part](docs/custom.md), [widgets in code](docs/code.md), [what comes next](docs/roadmap.md).
