# The first run

A list for trying Luxury UI on a real machine. Save your work first.

Coming from an older version? Press **Open its folder** in Settings, under Backup and copy that folder somewhere else. An older version may forget your settings when you go back to it, and the copy brings them back.

**Before Turn on**
1. Open `luxury.exe`. Only Studio opens. The taskbar and wallpaper stay as they are.
2. Click through the four tabs, press **Change it** and drag a widget on the picture.
3. Find `Restore Windows.cmd` in the folder, so you know where it is.

**After Turn on**
1. The bars appear, and the Windows taskbar hides if the setup asks for it.
2. Press Ctrl+Alt+Shift+R. Everything should go back to how it was. Turn it on again.
3. Open the launcher, the quick panel and the tray arrow.
4. Maximise a window. It should stop at the bar.
5. Press Win+D, then switch virtual desktops.
6. Play a video full screen. The bars should step aside and come back.
7. Unplug a screen or change its scaling, if you can.
8. Let the PC sleep and wake it.
9. In Task Manager, open Details. With Studio closed there are two `luxury.exe`: the desktop, which uses more memory, and its guard. End only the bigger one. Windows should go back to normal and the desktop should return after a few seconds. If you end both, nothing is left to put Windows back, so open `Restore Windows.cmd`.

**New in 0.5.0**
1. Click the weather, the song and a PC reading on a bar. Each one opens a small pop-up. Drag the line in the song pop-up.
2. In the launcher, type `?`, then `volume 30`, `timer 1 min` and the name of an app with one letter wrong.
3. Drop a text file on an app in the dock, then a file you don't need on the recycle bin. It should be in the recycle bin afterwards.
4. Drop a file on a folder widget. It should be copied, and the first one stays where it was.
5. Turn the microphone off and on, and switch to another speaker in quick settings.
6. Set a reminder for the next minute and open a full screen video. The reminder should still show.
7. Plan a shutdown in the launcher, then cancel it.
8. Make a scene for today and one for the weekend. Only the first should start. Then one for a second screen, and unplug it.
9. In the launcher, type `pick`. A magnifier follows the mouse, a click copies the colour, Esc stops it. Try it on a second screen too.
10. Keep a window on top from the dock's right-click menu, then turn Luxury UI off. The window should behave normally again.
11. In the launcher, type part of a file name, then `100 usd to eur`.
12. Click a note on the desktop and type. Esc or a click elsewhere saves it. Right-click a to-do list and choose Edit the text.
13. Hold Alt and drag a widget, on each screen. Then right-click it and choose Move, drag it, and hide it. Customize should show it as off. Choose Keep above windows and open a window over it, then go full screen in a video.
14. In Settings, This PC, pick another language and a bigger size, then go back to yours.
15. Press Ctrl+K and type `font`. Enter should lead to the setting.
16. Put two apps behind one icon in the dock. Right-click an app: its last files are at the top.
17. If you have them: headphones on Bluetooth for the battery part, a calendar link for the agenda, a Steam game started from the games part.
18. Press **Copy a report** and read what it says. There should be nothing private in it.

**New in 0.7.0**
1. Press **Make your own**. It should start with just your icons on your own wallpaper.
2. Press Next through the three steps, add a widget, click it again to remove it, then give the setup a name.
3. Press **Live view**. The app becomes a small strip at the bottom. Change the colour and move the strip by dragging it. **Done** brings the big window back where it was.
4. Press **Change it**, pick a widget, then **Live view**. Its settings should show in a small panel next to the real one.
5. Do the same with the window maximised, and on a second screen if you have one.

**Memory**

Leave the desktop alone for five minutes. In Task Manager, open Details and add up every `luxury.exe` (use the same memory column each time). Do it once with Studio open and once with it closed, and write both numbers down with the name of the setup.

**If something is wrong**

Open `Restore Windows.cmd`. To report a problem, press **Copy a report** in Settings, under Help and safety. The full log is `%LOCALAPPDATA%\LuxuryUI\log.txt`.
