# How it is built

One binary, three jobs.

```
luxury.exe             Studio, only while you are designing
luxury.exe --guard     starts the desktop and watches it
luxury.exe --shell     the desktop: bars, docks, widgets, launcher
```

Studio and the desktop talk through `WM_COPYDATA`. While you drag a slider, Studio sends the whole setup to the desktop at most every 50 ms. When Studio is closed it uses nothing.

## Keeping memory low

- Everything is drawn on the CPU with `tiny-skia` into one shared bitmap, then handed to Windows with `UpdateLayeredWindow`. There is no swap chain or GPU device per window.
- The shared bitmap is released half a second after the last redraw.
- Icons and photos that no bar or widget shows are dropped a few seconds after the launcher closes.
- After a menu or the launcher closes, Windows components nobody uses any more are unloaded and freed memory is handed back.
- Files are looked up by a short-lived copy of `luxury.exe` (`--find`) that asks the index Windows keeps, answers and exits. The desktop never loads the database parts of Windows.
- The standby clock and the full-screen launcher only exist while you see them.
- Photos are decoded at the size they are shown, never larger.
- Text is shaped with DirectWrite and kept as small alpha masks in a cache with a fixed limit.
- Data is only polled for parts that are on screen. A setup without a network graph never reads the network counters.
- The loop sleeps until the next thing is due instead of running on a fixed tick. The only regular wake-up is a check for full-screen windows every two seconds.

## Where things live

| Folder | What it holds |
|---|---|
| `model.rs`, `catalog.rs` | The setup itself, and the list of parts with their settings |
| `store.rs`, `share.rs`, `privacy.rs` | Saving, loading, checking, codes and files, and taking the place and date out of shared photos |
| `gfx` | Canvas, text, images, wallpaper art, palettes |
| `view.rs`, `modules.rs` | How a bar or widget is laid out and drawn. Used by both the desktop and the Studio preview, so they cannot drift apart |
| `feeds.rs` | Live data: system load, media, windows, weather, icons |
| `win` | Everything that touches Windows, one file per topic |
| `shell` | The running desktop |
| `studio` | The editor |
| `guard.rs` | The watcher |

## Adding a part

1. Add an entry to `ALL` in `catalog.rs` with its settings. Studio builds the settings page from it.
2. Add a function in `modules.rs` that returns a `Node`, and list it in the match.
3. If it needs live data, add a flag in `feeds.rs` and return it from `needs`.

## Installing

`win/install.rs` copies the running file to `%LOCALAPPDATA%\Programs\Luxury UI`, adds the shortcuts and an entry under `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\LuxuryUI`, and starts the desktop again if it was on. `studio/setup.rs` is the window around it. `win/update.rs` finds, checks and keeps a new version, which then runs with `--update` to take the place of the old file. Removing restores Windows first and stops there if anything could not be put back.

## When things go wrong

The guard starts the desktop, then checks every 20 seconds that it still answers. If the desktop crashes or stops answering, the guard restores Windows first and starts it again after. After three crashes in three minutes it gives up and leaves Windows normal. If the guard itself is stopped, the desktop notices and closes, putting Windows back on the way out.

Every change to Windows goes through `win/safety.rs`: old value written to disk first, then the change. Restoring works from that file alone, so it also works after a power cut. While that file exists, a one-time entry in `RunOnce` runs `luxury.exe --recover` at the next sign-in, in case nothing else gets the chance.

Each screen's wallpaper is recorded separately, and an entry is only crossed off once it has really been put back. A screen that is unplugged keeps its entry until it returns.
