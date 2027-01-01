# Pier user guide

**English** · [Português](guide.pt-BR.md) · [Back to README](../README.md)

## Features

- **Apps:** Pinned and running apps with magnification, drag-to-reorder, window lists, and count badges.
- **Customizable bar:** Put the dock on any edge of the screen, fit it to the icons or stretch it along the edge, and pick the icon size, material, and accent color.
- **Widgets:** Media player, GitHub (reviews, pull requests, commits, contributions), system (network, volume, Bluetooth, battery, clock, show desktop, system usage, notifications on Linux (dunst or the desktop's native server, with the dunst hook added automatically), macOS and Windows, and, on Windows only, Do Not Disturb, keyboard layout and the tray), weather, market (stocks, REITs and crypto), reminders saved in Documents, calendar, Pomodoro, AI usage, Git (branch and uncommitted changes of the repositories you add), local ports (open or stop the servers listening on your machine), and pipeline (the last GitHub Actions run of your repository).
- **Widget groups:** drag one widget onto another and hold until the outline turns solid to put both in a 2×2 card. Click the card to open every widget in one panel, and manage groups in **Settings** > **Widgets**.
- **App folders:** drag one pinned app onto another and hold until the outline turns solid to keep both in a folder. Click it to open the apps, and rename it in the panel.
- **GitHub at a glance:** The pull request and review counts can show an icon or a text label, so their meanings are visible without hovering.
- **AI agents:** Sessions from Claude Code, Codex, opencode, and Gemini CLI at a glance, and a click jumps to the terminal or IDE that started one. Clawd or a Pokémon can walk along the dock while a session runs, and a system notification sound can play when one asks for permission (silent while Do Not Disturb is on).
- **And more:** Keyboard shortcuts you can edit for each app, one-click updates, and an interface in English, Portuguese and Turkish.

## Installation

Download the installer for your platform from the [latest release](https://github.com/morfhq/pier-dock/releases/latest).

| Platform | File | Notes |
| --- | --- | --- |
| Windows 10 and 11 | `Pier_x.y.z_x64-setup.exe` | Installs to `%LOCALAPPDATA%\Pier` without admin rights. |
| macOS 12 or later | `Pier_x.y.z_universal.dmg` | Runs natively on Apple silicon and Intel Macs. |
| Linux (GNOME 45 to 51, KDE Plasma 6, Hyprland and Omarchy) | `install.sh` (recommended), `Pier_x.y.z_amd64.deb`, or `Pier_x.y.z_amd64.AppImage` | The installer handles the AppImage, launcher, and application menu without sudo or FUSE. Install the `.deb` with `sudo apt install ./Pier_x.y.z_amd64.deb`, or make the AppImage executable with `chmod +x` and run it. On KDE Plasma and Hyprland nothing else is needed; on GNOME, install the extension from Pier's settings. |

#### Linux installer

Run this command as your normal user:

```sh
curl -fsSL https://github.com/morfhq/pier-dock/releases/latest/download/install.sh | sh
```

Or download `install.sh` from the latest release and run it locally:

```sh
sh ~/Downloads/install.sh
```

It downloads the latest x86_64 AppImage, verifies its SHA-256 checksum, and installs Pier in `~/.local/share/pier`, with an application menu entry, icon, and `~/.local/bin/pier` command. No executable permissions or FUSE setup are needed. The command works from a terminal if `~/.local/bin` is on your `PATH`; the menu entry works independently. Downloads require `curl` or `wget`, plus `sha256sum`.

For an offline installation, download the AppImage too:

```sh
sh ~/Downloads/install.sh --appimage ~/Downloads/Pier_x.y.z_amd64.AppImage
```

Close Pier before reinstalling or removing it. To uninstall while keeping your settings:

```sh
sh ~/Downloads/install.sh --uninstall
```

The installer respects `XDG_DATA_HOME` and `XDG_BIN_HOME`; use the same values when uninstalling. Automatic updates remain available. Extracting the AppImage at launch avoids FUSE but adds startup time and needs temporary disk space.

The installer uses no distro package manager, but the application cannot run on every Linux system. Official Linux builds target **x86_64, glibc 2.35 or newer** (built on Ubuntu 22.04), with a graphical session and compatible graphics/system libraries. Alpine's musl environment and a stock NixOS installation need separate runtime compatibility support. ARM Linux is not currently built. GNOME and KDE behavior still follows the [Linux platform notes](#linux); the installer does not bypass GNOME's extension requirement.

### First launch

On its first launch Pier opens **Settings** and starts a short tour over the real dock and settings: a red glow moves from one control to the next, switching tabs and scrolling for you, with one sentence on what to do there. Doing the action moves the tour on, and **Next** always works too; while it runs, only the glowing control and the tour's own buttons answer. It starts with what your system needs (including whether Pier replaces your taskbar, Dash, Plasma panel or Dock), then visits the apps and the background of the dock, pinning an app, adding a widget, the dock's position, permissions on macOS, shortcuts (click the highlighted one and press a new combination to change it) and the app launcher, which can have its own shortcut (on KDE Plasma the tour also points at **Use in place of KRunner**, which stays off unless you turn it on). Pier's dock stays in view for the whole tour. On macOS the system Dock is hidden meanwhile, and comes back at the end unless you chose to replace it. The tour never changes a setting by itself. **Skip**, **Finish**, `Esc` or closing **Settings** ends it, and you can watch it again from **Settings** > **General**. With reduced motion or **Reduce visual effects**, the glow is a still ring. If something still needs setting up (the GNOME extension or macOS Accessibility), a notice appears in **Settings** and an amber dot appears on the app launcher.

Hover or focus that indicator to see what needs attention, then activate it to open Settings. The sound panel also shows the dock's scroll and right-click shortcuts.

The installers aren't code-signed yet, so your system warns you the first time you open Pier. The [code signing policy](https://www.pierdock.dev/code-signing-policy) describes how Windows releases will be signed.

- **Windows:** When SmartScreen appears, select **More info**, and then select **Run anyway**.
- **macOS:** Drag Pier to **Applications** and open it. When macOS says it can't verify the app, go to **System Settings** > **Privacy & Security** and select **Open Anyway**. Alternatively, run `xattr -dr com.apple.quarantine /Applications/Pier.app` in Terminal.
- **Linux:** On GNOME, open Pier's settings and select **Install extension**, and then log out and log back in. The extension lets Pier see and focus windows, reserve screen space, draw the glass behind the dock and panels, hide the Dash, show the desktop, and register shortcuts. On KDE Plasma there is nothing to install: in an X11 session the dock lists windows, reserves screen space and blurs with KWin.

### Updates

Pier checks for updates shortly after it starts and every 12 hours, and never restarts on its own. When a new version is available, a dot appears on the app launcher. Select it (or **Update to x.y.z** in the tray menu), and then select **Install and restart** in **Settings** > **General**. To stop checking, turn off **Check for updates automatically** there.

In-app updates work with the Windows installer, the macOS app, and the AppImage (including Linux installations made with `install.sh`). If you installed the `.deb` package, download and install each new version from the releases page.

## Usage

- **Click** an app to open or focus it (clicking the active app minimizes it; with several windows, clicking cycles through them). **Shift+click** opens a new instance.
- **Right-click** an app to see its windows, pin or unpin it, or close it. Right-click the dock background to open settings or quit.
- **Click** a divider to open its removal menu; it can also be reached with the keyboard.
- **Drag** pinned apps to reorder them. To pin an app, drop it on the dock or add it in **Settings** > **Apps**.
- **Click** a widget to open its panel. On the volume widget, scroll to adjust the volume and right-click to mute.
- **Scroll** over the dock to switch to the next or previous profile, one at a time. Each profile has its own pinned apps, widgets, groups, order, and accent color. Create and edit profiles in **Settings** > **Profiles**. With the dock on all monitors, you can also give each monitor its own profile there.
- **Drag** a widget onto another, or onto a group card, and hold until the outline turns solid to create or extend a group. Click the card to open the group; use each widget's X to remove it or **Ungroup** to undo the group.
- In the sound panel, **Default output** selects the system output; **App audio** shows the controls for individual apps. On supported platforms, each app can use a separate output.
- **Press** <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>1</kbd>…<kbd>9</kbd> (<kbd>Control</kbd>+<kbd>Option</kbd>+<kbd>1</kbd>…<kbd>9</kbd> on macOS) to open or focus the app in that position.
- **Change a shortcut** in **Settings** > **Apps**: click it and press the new combination (<kbd>Esc</kbd> cancels). It needs <kbd>Ctrl</kbd>, <kbd>Alt</kbd>, or <kbd>Super</kbd>/<kbd>Cmd</kbd> with another key; function keys also work alone. A custom shortcut follows the app when it moves, works past the ninth position, and takes over the default of a position that used the same combination. Open the app's row to clear it or restore the default. If the system refuses a combination, it is marked **Inactive**; macOS and older GNOME extensions don't report this. On GNOME, custom shortcuts need the latest Pier extension. A shortcut is tied to the key's position and shown with its US-layout name, so on other layouts the letter shown may differ from the one printed on the key.
- **Open the launcher from anywhere:** in **Settings** > **Apps**, record a shortcut on the **App launcher** row. There is no default, and the launcher doesn't need to be in the dock. It opens in the middle of the monitor in use (on some systems, the dock's monitor); press the shortcut again, <kbd>Esc</kbd>, or click outside to close it.
- **Search beyond apps** in the launcher: type a sum (`+ - * / ^ %`, parentheses, decimals with a point or a comma) and press <kbd>Enter</kbd> to copy the result; find system settings (every System Settings module on KDE; Bluetooth, sound, and network on GNOME, Cinnamon, Windows, and macOS); or, on Linux and macOS, start a line with a program in your `PATH` to get **Run command**. Commands run without a terminal, only on an explicit <kbd>Enter</kbd> or click.
- **Use the launcher in place of KRunner** (KDE Plasma): turn on **Use in place of KRunner** below the launcher's row. Pier takes KRunner's global shortcuts (such as <kbd>Alt</kbd>+<kbd>Space</kbd> and <kbd>Alt</kbd>+<kbd>F2</kbd>) for the launcher and gives them back when you turn the option off or quit Pier. The dedicated **Search** key and the clipboard command stay with KRunner. KRunner stays installed and running, so typing on the Plasma desktop still opens it. If Pier is killed, the keys are given back the next time it starts with the option off.

## Platform notes

### macOS

Pier asks for these permissions:

- **Accessibility** (**System Settings** > **Privacy & Security** > **Accessibility**) to list, focus, minimize, and close windows. Without it, Pier still shows running apps and can focus, hide, and quit them. Pier's settings show a **Grant permission** button that requests it.
- **Automation**, the first time Spotify or Music plays something, so the media widget can read and control them through AppleScript.
- **Screen Recording** (macOS 14 or later), the first time the window previews open, so each card shows a thumbnail of the window. Without it, the cards show the app icon.
- **System Audio Recording** (macOS 14.2 or later), the first time you move an app's slider in the volume panel. Pier passes that app's audio through itself to change its volume. Without it, the panel lists the apps but can't change their volume, and shows a button that opens the setting.
- **Full Disk Access** (**System Settings** > **Privacy & Security** > **Full Disk Access**), only for the notifications widget, which reads the Notification Center database. Turn Pier on in the list, then reopen it. Dismissing a notification in Pier doesn't remove it from Notification Center, and muting an app is done in its notification settings, which each row opens.

Because the app isn't signed with an Apple Developer ID yet, macOS asks for the Accessibility, Screen Recording and System Audio Recording permissions again after each update, and Full Disk Access has to be turned on again.

macOS has some limitations compared to Windows:

- Apps can't reserve screen space, so maximized windows extend under the dock. To avoid this, set **Hide automatically** in **Settings** > **Appearance**.
- The native Dock can't be removed. Pier sets it to auto-hide with a very long reveal delay and restores your original preferences when it quits.
- The media widget supports only Spotify and Music.
- The Wi-Fi widget shows the network name and the networks nearby only if Pier has Location permission. Its panel asks for it.
- The Bluetooth widget asks for Bluetooth permission the first time, can't turn Bluetooth on or off (macOS doesn't allow it), and doesn't show device battery levels.

### Linux

Pier supports GNOME 45 to 51 on Wayland and X11 through its GNOME Shell extension. The extension also draws the blurred glass material behind the dock and its panels, with rounded corners, on GNOME. On Wayland compositors with `zwlr_layer_shell_v1` and `libgtk-layer-shell` installed (such as KDE Plasma 6, Hyprland, and wlroots compositors like Sway), Pier runs natively as a layer surface: on KDE Plasma 6 it lists and controls windows, reserves screen space, handles fullscreen hiding, tracks the cursor, and registers shortcuts through KDE's global shortcut service (KGlobalAccel); on Hyprland (including Omarchy) it does the same through Hyprland's own socket, shows window previews when `grim` is installed, and with a dock on every display each one hides on its own; on wlroots compositors with `zwlr_foreign_toplevel_manager_v1` it lists and controls windows and reserves screen space. On X11 sessions it lists windows and reserves screen space via EWMH (and blurs with KWin on KDE). Without layer-shell on Wayland (such as GNOME without the extension or systems missing `libgtk-layer-shell`), it falls back to XWayland. Pinned apps and widgets work everywhere.

On KDE Plasma, **Replace the system bar** sets every panel to **Auto hide** and puts the previous modes back when you turn it off or quit Pier (after a crash, on the next start). The option stays off until you choose it, also after an update or **Reset everything**. Pier never removes a panel. In auto hide a panel still appears when the mouse touches its edge; to make it vanish, right-click it, select **Show Panel Configuration**, and then **Delete Panel**.

To use the glass material, keep the dock on another monitor, or have it follow the cursor on GNOME, you need version 6 of the extension. If **Settings** > **General** offers to update it, select **Update the extension**, and then log out and log back in.

Running as an AppImage, Pier adds its own menu entry and icons to `~/.local/share` on the first launch, so the dock shows up in the application menu without any manual setup.

## Configuration

Pier stores its settings in `config.json`:

- **Windows:** `%APPDATA%\pier\config.json`
- **macOS:** `~/Library/Application Support/pier/config.json`
- **Linux:** `~/.config/pier/config.json`

If you used Pier when it was called WinDock, Pier imports your settings, GitHub token, and launch-at-login setting the first time it runs. On GNOME, reinstall the extension from Pier's settings.

## Troubleshooting

### Hover feels slow

If hover animation feels sluggish, try **Settings > Appearance > Reduce visual effects**. It disables blur and decorative dock/icon shadows while keeping your widgets and animations. Turning it off restores your chosen material.

### The taskbar or Dock doesn't come back

Pier restores the native taskbar (or the macOS Dock) when it quits. On Windows a small helper process also restores the taskbar when Pier is killed, for example from Task Manager. If the taskbar is still missing (or on macOS), run the following command to restore it:

```sh
%LOCALAPPDATA%\Pier\pier.exe --restore-taskbar                # Windows
/Applications/Pier.app/Contents/MacOS/pier --restore-taskbar   # macOS
```

On GNOME, the Dash comes back automatically. On KDE Plasma, the panels come back when Pier quits, or on the next start after a crash; `pier --restore-taskbar` restores them too.

## Contributing

Found a bug or have an idea? [Open an issue](https://github.com/morfhq/pier-dock/issues/new/choose). To build Pier from source, run the tests, or send a pull request, see [CONTRIBUTING.md](../CONTRIBUTING.md).

## License

Copyright © 2026 Nathan Ferreira and Matheus Basilio.

Pier is free software: you can redistribute it and/or modify it under the terms of the [GNU General Public License](../LICENSE) as published by the Free Software Foundation, either version 3 of the License, or (at your option) any later version.

Pier is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY; without even the implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU General Public License for more details.
