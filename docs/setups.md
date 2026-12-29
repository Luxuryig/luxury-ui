# Setups

A setup is one JSON file in `%LOCALAPPDATA%\LuxuryUI\profiles`. It has five parts, and each can be taken on its own.

| Part | Holds |
|---|---|
| `theme` | Colours, glass, shape, type, motion |
| `surfaces` | Bars, docks and widgets, each with its parts and optional own style |
| `wallpaper` | Mode, style, colours, seed |
| `system` | Taskbar, colour mode, borders, corners, tiling |
| `launcher` | Shortcut, layout, size |

Values are checked when a setup is loaded. Numbers are kept inside safe limits, broken colours are refused, and unknown parts are skipped, so a setup made by someone else cannot do more than change how things look.

## Codes and files

- A **code** starts with `LUXE1-` and is the compressed setup as text. It carries no pictures.
- A **code for one piece** starts with `LUXW1-` and holds a single widget, bar or dock. It is added to the open setup and follows its look.
- A **`.luxe` file** is the same setup with a picture wallpaper packed in.

These are removed before sharing, and again when a setup from someone else is opened:

- Pinned apps, what shortcuts open and what they are called, and the list of apps that are never tiled
- City names, your name in a greeting, notes, to-do lists, countdowns, dates and habits
- Photo, file and folder paths, and wallpaper folders
- The switch that remembers what you copy, so nobody turns it on for you

Whoever opens your setup keeps their own pinned apps.

A setup may be 512 KB without its picture, and the picture 40 MB and 150 million pixels. Larger files are refused before they are opened.

## A gallery

[luxury-ui.com](https://luxury-ui.com) shows setups and widgets people sent in, as codes you copy. Every one is looked at first.

Studio can't open the gallery by itself yet. The plan is a plain index anyone can host:

```json
{
  "version": 1,
  "setups": [
    {
      "name": "Velvet Hour",
      "author": "someone",
      "tagline": "Floating bar, magnifying dock, rose light",
      "colors": ["#1C1418", "#F08CA6", "#F6C28B"],
      "preview": "https://example.org/velvet-hour.png",
      "file": "https://example.org/velvet-hour.luxe",
      "sha256": "..."
    }
  ]
}
```

A setup is data, so a list like this can be a folder on any web host. Studio would check the hash, load the file the same way as one from disk, and show it before anything is applied.

## Coming from Seelen UI

If Seelen UI has been used on the PC, the Setups page shows "Copy my Seelen setup". It reads the files in `%APPDATA%\com.seelen.seelen-ui` and makes a new setup from them. Those files are only read, never changed, and the clipboard history in that folder is not opened.

| Copied | Not copied |
|---|---|
| The bar and its parts, in order | Custom parts written in code, except weather and plain text |
| The dock, its size, its tiles and its pinned apps | Unread badges on app icons |
| Hiding, including "when a window covers it" | Animated wallpapers and wallpaper rotation |
| Colours and corners of an active theme of your own | The rest of a theme's CSS |
| Clock and music widgets with their size, colours and place on the desktop | Other widgets from the Seelen store |
| Weather, calendar, system and note widgets, as Luxury UI parts | Seelen UI's own icons. The start button is a plain ring |

Make the copy while Seelen UI is running, so the places of your widgets can be read. Weather that found your city by itself keeps doing so. Then quit Seelen UI before pressing Turn on. Luxury UI warns you if it is still running.
