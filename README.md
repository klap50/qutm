<div align="center">

# Qutm

**Quest Tracker Improved - a Path of Exile 2 overlay**

[Download](https://github.com/Vyary/qutm/releases/latest) · [Website](https://qutm.app) · [Changelog](https://qutm.app/changelog) · [Discord](https://discord.com/invite/TfpK2fnCmF) · [Patreon](https://patreon.com/qutm) · [Issues](https://github.com/Vyary/qutm/issues)

</div>

---

A lightweight, transparent overlay that guides you through the campaign without missing quests, items, or rewards.

Qutm is built to be **simple and lightweight**, with **Linux & Windows as a main focus** (macOS builds are published too). It sticks to the essentials: a campaign zone guide, layout maps, and quick price checks. No account and no telemetry.

> This product isn't affiliated with or endorsed by Grinding Gear Games in any way.

## Features

- **Zone guide** - step-by-step progression, updated automatically as you change zones, with a built-in guide editor and import/export
- **Layout widget** - points of interest for the current zone, with a built-in layout editor and import/export
- **Price check** - hover an item and get its price, with filters and a link to open the trade search
- **Inventory scan (Beta)** - add items to a virtual inventory and see the top 10 most expensive items
- **Guided tours** - built-in walkthroughs for each widget
- **Auto-updates** and minimal performance impact

## Default shortcuts

| Action | Shortcut |
|---|---|
| Interact / passthrough toggle | `Ctrl` + `Shift` + `F` |
| Price check item | `Alt` + `D` |
| Scan inventory (Beta) | `F5` |
| Return to game | `Esc` |

All shortcuts can be changed in Settings.

## Linux & Wayland

Linux is a first-class target. On Wayland, Qutm adds a few compositor-aware paths so the overlay can stay above the game and remain usable without fighting the desktop.

### Overlay layer (`wlr-layer-shell`)

On compositors that implement `zwlr_layer_shell_v1` — including **Pop!_OS COSMIC**, Hyprland, Sway, River, and LabWC — Qutm can run as a Wayland **Overlay** surface: it stays above Path of Exile 2, does not steal focus, and does not drop behind when you click the game.

Install the runtime library (loaded dynamically; not required to *build* Qutm):

| Distro | Package |
|---|---|
| Pop!_OS / Ubuntu / Debian | `sudo apt install libgtk-layer-shell0` |
| Arch / Fedora | `gtk-layer-shell` |

If the library is missing or the compositor does not support layer-shell (for example many GNOME/KDE setups), Qutm logs that and continues with a normal window.

### Global shortcuts on Wayland

1. **Portal first** — Qutm tries `xdg-desktop-portal` **GlobalShortcuts** (GNOME, KDE, Hyprland, and others). The desktop may prompt once and can remap the preferred keys.
2. **CLI toggle** — when the portal is unavailable (notably **Pop!_OS COSMIC**), bind a custom desktop shortcut to:

```bash
qutm --toggle-passthrough
# alias:
qutm --toggle-overlay
```

Qutm must already be running. The command talks to the live instance over `$XDG_RUNTIME_DIR/qutm.sock` and exits immediately.

- **COSMIC:** Settings → Input Devices → Keyboard → Custom shortcuts → command above (or the full AppImage/binary path).
- **GNOME:** Settings → Keyboard → Keyboard Shortcuts → Custom → same command.

On X11, Windows, and macOS, shortcuts use the usual global-shortcut plugin.

### Auto passthrough

Enabled by default (Settings → Application). While interactive mode is on, clicking empty overlay space — or when the overlay hides — returns clicks to the game. Manual `Ctrl+Shift+F` and `Esc` still work.

### X11 / XWayland and KDE

- To force the X11/XWayland GTK backend: `GDK_BACKEND=x11`.
- On KDE Wayland, the existing KWin keep-above rule offer is unchanged.

## Install

Download the latest version from the [Releases page](https://github.com/Vyary/qutm/releases/latest), run it, and follow the quick setup.

| Platform | Package |
|---|---|
| Linux | `.AppImage`, `.deb`, `.rpm`, Arch `.pkg.tar.zst` |
| Windows | `.exe` or `.msi` |
| macOS | `.dmg` (Apple Silicon and Intel) |

Linux is the main focus. Windows and macOS builds are also available, and compatibility reports are welcome.

## Setup

1. Select your `Client.txt` (in the game's `logs` folder)
2. Set the overlay shortcut
3. Choose your widgets and league (optionally take the guided tour)

Qutm reads `Client.txt` to show or hide the overlay and track your current zone. When you press the price-check or inventory-scan shortcut, it sends a single `Ctrl+C` to the focused window and reads the clipboard once for the hovered item. The only other synthetic input is `Alt+Tab`, used when you click the overlay to return to the game.

Qutm does not read game memory, inject code, capture the screen, or collect telemetry.

## Other tools

If you need something with a broader feature set, these community tools are worth a look:

- [Exile-UI](https://github.com/Lailloken/Exile-UI) - AutoHotkey-based overlay for Path of Exile 1 and 2 with item info, price checking, campaign tracking, and other utilities.
- [ExileCompass](https://github.com/juddisjudd/exilecompass) - Overlay for Path of Exile 1 and 2 with campaign progress tracking, reward checklists, build and gem management, stash search, and run timers.
- [Exiled Exchange 2](https://github.com/Kvan7/Exiled-Exchange-2) - Path of Exile 2 price-checking overlay with trade search helpers, forked from Awakened PoE Trade.
- [poe2k](https://poe2k.com/) - Path of Exile 2 tool database, with an overlay for price checks and trade lookups.
- [Sidekick](https://github.com/Sidekick-Poe/Sidekick) - Companion app for Path of Exile 1 and 2 with price checking and map modifier warnings.

## Development

**Requirements:** [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your platform

```bash
git clone https://github.com/Vyary/qutm.git
cd qutm
npm install
npm run tauri dev
```

Build a release binary:

```bash
npm run tauri build
```

**Linux notes for contributors:** `GDK_BACKEND=x11` forces the X11/XWayland GTK path during `tauri dev`. On Wayland, install `libgtk-layer-shell0` (or distro equivalent) to exercise the Overlay layer path locally.

## Contributing

Bug reports, layout suggestions, and pull requests are welcome via [Issues](https://github.com/Vyary/qutm/issues) or the [Discord](https://discord.com/invite/TfpK2fnCmF).

## License

Apache License 2.0 - see [LICENSE](https://github.com/Vyary/qutm/blob/main/LICENSE).
