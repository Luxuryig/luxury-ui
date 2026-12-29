# What Windows allows

Windows 11 has no official way to replace its shell. This is what each feature stands on.

## Documented

| Feature | Uses |
|---|---|
| Reserving space for bars | `SHAppBarMessage` |
| Hiding the taskbar | `ABM_SETSTATE` auto-hide plus hiding its window |
| Coloured borders, corner shape | `DwmSetWindowAttribute`, Windows 11 only |
| Window previews | DWM thumbnails |
| Wallpaper | `IDesktopWallpaper` |
| Media controls | `GlobalSystemMediaTransportControlsSessionManager` |
| Visualizer | WASAPI loopback |
| Tiling | `SetWindowPos` |
| Darker background | Our own see-through windows, one per screen, placed under the window in use. No other app is changed |
| Copied texts in the launcher | `AddClipboardFormatListener`, only while switched on. Kept in memory. Contents marked private by the app they come from are skipped |
| Volume of each app | `ISimpleAudioVolume`, the same setting as the Windows volume mixer |
| Screen brightness | `SetMonitorBrightness` for monitors that accept it, the panel driver on laptops. The slider hides when neither answers |
| Recycle bin part | `SHQueryRecycleBin` once a minute; Windows asks before emptying it |
| Stay awake | `SetThreadExecutionState`, which ends by itself when Luxury UI stops |
| Rounded screen corners, hot corners | Small windows of our own in the corners, hidden under full-screen apps |

## Not documented

| Feature | Uses | If Microsoft changes it |
|---|---|---|
| Blur behind bars | `SetWindowCompositionAttribute` | Bars become plain see-through |
| Virtual desktops part | The `VirtualDesktops` registry values, and the Ctrl+Win+Arrow shortcut to switch | It shows a single desktop |
| Light and dark switch | The `Personalize` registry values Settings uses | The switch stops working |

Pressing Win+D raises the desktop above everything pinned to the bottom, widgets included. Luxury UI watches for that and lifts its widgets again. This still needs checking on real machines.

## Not possible, or not done on purpose

- **Tray icons inside our bar.** They belong to the taskbar, and Windows has no way to ask for them. The tray part shows the real taskbar for a moment instead.
- **New minimise and maximise animations.** They belong to the window manager. Changing them means injecting code into other programs, which breaks games with anti-cheat, so we don't.
- **Borders on apps running as administrator.** Windows blocks a normal program from touching them.
- **System-wide fonts.** It takes registry edits that can leave Windows unreadable. Fonts change inside Luxury UI only.

## Your own choices come first

- A wallpaper you pick in Windows while a setup is on stays, through sleep and sign-in, until you switch setups or turn Luxury UI on again. It is also what you keep when you turn it off.
- The same goes for light or dark mode when you change it yourself.
- Shortcuts with Ctrl+Alt are skipped when those keys type a letter on one of your keyboard layouts. Studio says so next to them.

## Known limits

- The soft shadow around a floating bar is part of its window, so a click on it does not reach what is behind.
- The darker background and the launcher's dimming use one see-through window per screen. Windows may keep a picture the size of the screen for each, counted under Desktop Window Manager.
- Studio and the bars are custom drawn and do not talk to screen readers yet.
- With several virtual desktops, each one gets its own wallpaper back while you are on it. A desktop you are not on gets its picture back the next time Luxury UI starts or stops there.
