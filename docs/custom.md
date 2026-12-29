# Your own part

The **Custom** part shows a text file. Anything that can write a file can feed it: a script, a game mod, a home server, or you in Notepad. When the file changes, the part changes with it, usually within two seconds.

1. Add **Custom** to a widget or a bar on the Layout page.
2. Press **Make an example to edit**, or choose a text file you already have.
3. Save the file. That is all.

## What a line can be

| Line | Shows |
|---|---|
| `# 21.5°` | Big number or title |
| `Window is closed` | Normal text |
| `> Living room` | Quiet text |
| `* Heating is on` | Text in your accent colour |
| `bar 64 Humidity` | A bar filled to 64% with a name |
| `chart 18 19 21 20` | A small line chart |
| `---` | A thin line |

A bar on the edge of the screen has room for one line, so it shows the first one.

## A small script

This PowerShell script writes the free space on drive C every minute.

```powershell
while ($true) {
  $d = Get-PSDrive C
  $full = [math]::Round($d.Used / ($d.Used + $d.Free) * 100)
  "> Drive C`n# $([math]::Round($d.Free / 1GB)) GB free`nbar $full Used" | Set-Content "$env:LOCALAPPDATA\LuxuryUI\custom\drive.txt" -Encoding utf8
  Start-Sleep 60
}
```

## Limits

- The first 32 KB and 40 lines are read.
- The file is only read. Nothing in it is run, and links are plain text.
- The path is removed when you share the setup, so nobody sees where your file is.
