# Notepad of Exile Mini

**Passive Tree and Skill Gems Overlay for Path of Exile 1**

A compact always-on-top leveling overlay. It keeps passive-tree stages, gems,
links, and build notes visible without constant Alt-Tabbing.

> This application is for Path of Exile 1 only. It does not support PoE 2.

## Download

<p align="center">
  <a href="https://github.com/Freeman4848/Notepad-of-Exile-Mini/releases/download/v0.1.0/Notepad-of-Exile-Mini-Windows-x86_64.zip">
    <img src="assets/download-windows.svg" width="900" alt="Download for Windows">
  </a>
</p>

<p align="center">
  <a href="https://github.com/Freeman4848/Notepad-of-Exile-Mini/releases/download/v0.1.0/Notepad-of-Exile-Mini-Linux-x86_64.AppImage">
    <img src="assets/download-linux.svg" width="900" alt="Download for Linux">
  </a>
</p>

**Windows 10/11 x86_64 and Linux x86_64 · v0.1.0**

## Screenshots

### Passive tree and gems for the selected leveling stage

![Level 1-12 tree and gems](screenshots/split-zoom.png)

### Compact mode while playing

![Compact one-row mode](screenshots/mini.png)

## Requirements

Path of Exile must run in **Windowed** or **Windowed Fullscreen (Borderless)**
mode. Exclusive fullscreen prevents normal desktop overlays from appearing
above the game.

## Quick Start

### Windows 10/11 x64

1. Extract the Windows ZIP.
2. Run `Notepad-of-Exile-Mini.exe`.

No installer is required. `Create Desktop Shortcut.cmd` is optional.
Use `RESET_NOE_COMPLETELY.cmd` only when replacing an older test build.

### Linux x86_64

1. Download the AppImage.
2. Open Properties, enable **Allow executing file as program**, and double-click it.

Terminal alternative:

```bash
chmod +x Notepad-of-Exile-Mini-Linux-x86_64.AppImage
./Notepad-of-Exile-Mini-Linux-x86_64.AppImage
```

Optional application-menu and desktop icons:

1. Download `install-linux-shortcut.sh` beside the AppImage.
2. Run:

```bash
bash install-linux-shortcut.sh
```

`LOAD` uses the native desktop file picker; `zenity` is not required.
The tray requires AppIndicator/StatusNotifier support.

## Hotkeys

- `Ctrl+Shift+F`: show and focus the overlay.
- `Ctrl+Shift+X`: show it for 10 seconds, then return to compact mode.
- Pressing `Ctrl+Shift+X` again restarts the timer.

## Controls

- `Notes`, `Gems`, `Passive Tree`: switch the displayed PoB section.
- Stage selector: switch PoB leveling stages such as `1-12` or `Maps`.
- `LOAD`: import a Path of Building XML file.
- `SPLIT`: show the passive tree and gems together.
- `UP`: expand for 10 seconds, then return to compact mode.
- `MINI` / `FULL`: collapse to one row or restore the full window.
- `PIN`: toggle always-on-top.
- `WINLOCK`: prevent accidental window movement and resizing.
- `TREELOCK`: prevent accidental passive-tree zooming and panning.
- `F-` / `F+`: change text size.
- `U-` / `U+`: change interface scale.
- `Hide labels`: hide passive labels to free tree space.
- `Hide Menu`: hide the upper settings row.

Use the mouse wheel over the tree to zoom around the pointer. Drag the tree
with the left mouse button when `TREELOCK` is disabled.

## Tray

- `Open`: show the overlay.
- `Close`: minimize the overlay while keeping the tray available.
- `Exit`: close the overlay and remove its tray icon.

## Safety

NoE Mini reads only the PoB XML file selected by the user. It does not read
Path of Exile memory, inject into the game, automate input, or modify game
files.

### VirusTotal

- [Linux AppImage: 0/64](https://www.virustotal.com/gui/file/d4d3799cc9d8894a2e8db7854d269582c8f7413c94f91f2cedd0fc6c427962da)
- [Windows x64: 0 detections](https://www.virustotal.com/gui/file/3a6f9680e95dc1a1be6759b884743289d50697ac2c58f1f291047fa69ac5e09e)

## License

MIT. See `LICENSE`.
