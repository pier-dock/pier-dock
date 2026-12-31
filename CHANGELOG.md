# Changelog

What changed in each version of Pier. The app shows these notes once after it updates, so write them for users. Add a `## <version>` section before tagging a release, in this file and in `CHANGELOG.pt-BR.md`.

## 0.32.0

### Hyprland and Omarchy
- **Native support:** Pier now works with Hyprland, and with Omarchy, which is built on it. It lists and controls windows, reserves screen space, hides in full screen, and registers `Ctrl+Alt+1` to `9` without touching shortcuts you already use.
- **Menus and panels:** right-click menus open where you click, and panels stay open until you click outside them.
- **More than one display:** with a dock on every display, each one hides and shows on its own.
- **Omarchy:** the system start button opens Omarchy's menu, and the sound, network and Bluetooth settings open its panels.

### New settings window
- **Sidebar:** the tabs now live in a sidebar, and the window opens larger, or at the size of the usable screen area on smaller displays.
- **Widgets:** each widget is a card with a live preview. Filter them by category or status, and open a widget to change its options.
- **Appearance:** pick the icon pack from samples of the apps pinned to your dock. There is also a new accent color, **Frost**, a muted blue-gray.

### Icon pack
- **Your apps' own icons:** **Original** now takes the logo from each app's own icon and puts it on a dark tile, so apps the pack didn't cover match the others.
- **Black and White:** these are the new names of **Mono Dark** and **Mono White**, and your choice is kept. Apps without a drawn logo now use their own icon in grays.

### Solid material
- **New look:** the dock and panels now use the same neutral gray as the settings window, slightly translucent and with blur where the system supports it. For a fully opaque dock, turn on **Reduce visual effects** in **Settings > Appearance**.

### Fixes
- **Magnification:** icons stay sharp when the dock magnifies them.
- **Widgets in Settings (Linux and macOS):** clicking the check mark turns a widget off right away, and on every system the cards no longer change places as you turn them on and off.
- **Web apps (Linux):** an installed web app gets its own icon instead of joining the pinned browser.
- **Notifications (Linux):** they keep arriving when the notification server starts after Pier or restarts.
- **Docks on Wayland:** "All displays" no longer puts two docks on the first display.

## 0.31.0

### App folders
- **Group your apps:** drag one pinned app onto another and hold until the outline turns solid to put both in a folder, which takes a single place on the dock. Click it to open the apps.
- **Manage folders:** rename a folder or remove apps from it in its panel, and right-click it to ungroup. You can also create and ungroup folders in **Settings > Apps**. Each profile keeps its own folders.

### Icon pack
- **More icons:** the Pier icon pack now covers more than 200 apps, with redrawn icons.
- **Three styles:** choose **Original**, with each app's colors, **Mono Dark** or **Mono White** in **Settings > Appearance > Icon pack**. If you used the **Pier** pack, you are now on **Original**.

### Turkish
- **New language:** Pier is now available in Turkish. It follows the system language, or you can pick **Türkçe** in **Settings > General > Language**, which is now a list with flags.

## 0.30.0

### Pier icon pack
- **New icon set:** **Settings > Appearance > Icon pack** now offers **Pier** alongside the system icons. It replaces supported apps' icons with dark squircle glyphs, including VS Code, Spotify, Terminal, Brave, browsers, editors, files, communication apps and more. Apps without a Pier glyph keep their system icon.
- **Appearance:** you can switch back to **System** icons at any time in **Settings > Appearance**.

### Liquid glass on GNOME
- **GNOME:** the dock and widget panels now draw the blurred glass material behind them, with rounded corners, instead of falling back to the solid material. Choose **Liquid glass** in **Settings > Appearance**.
- **Extension:** this needs version 6 of the Pier GNOME Shell extension. If **Settings > General** offers to update it, select **Update the extension**, then log out and log back in.
- **GNOME 50 and 51:** the extension now installs and runs on GNOME Shell 50 and 51.

### Native Wayland and Linux
- **Native Wayland:** on KDE Plasma 6 and wlroots compositors (Sway, Hyprland), the dock now runs as a native Wayland layer surface. On Plasma 6 it also lists and controls windows, reserves screen space, hides over full-screen apps, tracks the pointer and registers shortcuts via KWin scripting; on wlroots compositors it lists and controls windows and reserves screen space.
- **Installer:** added the per-user Linux installer `install.sh`, which installs or updates the AppImage, launcher and app menu entry without sudo or FUSE, and configures autostart to extract and run without FUSE.
- **Window and media memory:** icon and media thumbnail caches are now bounded so long-running sessions release unused images.

### Fixes
- **Linux icons:** `.desktop` files installed in extra XDG or Snap directories, with a UTF-8 BOM, quoted values or localized names, are now recognized, and apps launched from custom `.desktop` files no longer lose their icons in the dock. KDE and GTK icon theme settings are read alongside gsettings, and webp/jpg/ico/bmp icons are decoded.
- **Vertical dock:** a vertical dock that overflows now wraps into columns instead of clipping, and top bar spacing on vertical layouts is fixed.

## 0.29.0

### Git widget
- **New widget:** the **Git** widget shows the current branch and how many files have changes, in amber when there are changes and in red on conflicts. Click it to see your repositories, pin one or open its folder.
- **Repositories:** add one, or pick a project folder to add every repository inside it. With none pinned, the widget follows your latest AI session. Turn it on in **Settings > Widgets**.

### Local ports widget
- **New widget:** the **Local ports** widget lists the dev servers and other processes listening on a port above 1024. Open `localhost` in the browser or stop the process from the list: stopping asks for a second click, and **Force** only shows up if the process keeps running.

### Pipeline widget
- **New widget:** the **Pipeline** widget shows the status and duration of the last GitHub Actions run of your repository, on its current branch. Click it to see the recent runs and open their logs on GitHub.
- **Setup:** it uses the same repositories as the Git widget and the GitHub account you connected to Pier.

### Fixes
- **macOS:** the dock now hides while an app is full screen, such as a video in the browser or a game, and no longer comes back when the mouse touches the screen edge. With the dock on all displays, only the one on that monitor hides.
- **Linux:** the dock now hides while an app is full screen, such as a video in the browser or a game. With the dock on all displays, only the one on that monitor hides. On KDE with Wayland the dock still stays on top.

> **GNOME:** to hide only the dock on the full-screen app's monitor, the extension needs an update. In **Show the dock on**, select **Update the extension**, and then log out and log back in.

## 0.28.0

### Notifications widget (Windows and macOS)
- **Now on Windows and macOS:** the **Notifications** widget, until now only on Linux, also works on these systems. Turn it on in **Settings > Widgets**.
- **Windows:** it reads the notification center. Click a notification to open its app. Dismissing removes it from Windows too, and muting an app only hides it in Pier.
- **macOS:** it needs **Full Disk Access**, which the panel helps you turn on. Dismissing only hides the notification in Pier, and each row opens the app's notification settings, where you can mute it. Since the app isn't signed with an Apple Developer ID yet, you have to turn the access on again after each update.

### Liquid Glass (macOS 26)
- **New look:** the dock, popups and window previews are less grey and closer to the system Dock and Control Center. They stay dark when the system is in light mode, so the text is readable.

### Do Not Disturb widget (Windows)
- **New icon:** it is now a moon, so you can tell it apart from the notifications bell.

### Fixes
- **Windows:** with the dock on all displays, a full-screen app now hides only the dock on its own monitor, and that dock stays hidden while you use another monitor.

## 0.27.0

### Notifications widget (Linux)
- **New widget:** the **Notifications** widget shows how many notifications are unread. Click it to see them in a list, where you can dismiss them, select several, mute apps and clear everything.
- **Servers:** it works with dunst or with your desktop's own notification server, such as GNOME or KDE. With the desktop's server, muting an app hides it from Pier's list, but its banners still show up. Turn the widget on in **Settings > Widgets**.

### Do Not Disturb widget (Windows)
- **New widget:** turn Windows Do Not Disturb on and off with one click on the dock. The icon follows the mode, even when Windows changes it. Turn the widget on in **Settings > Widgets**.

### AI agents
- **Sound alert:** a system notification sound can play when an agent asks for permission, and it stays silent while Do Not Disturb is on. It is off by default: turn on **Sound alert** in the agents widget options and pick a sound.

## 0.26.0

### Market widget
- **Cryptocurrencies:** prices now come from CoinGecko, so they no longer need a brapi key. Stocks and REITs still come from brapi.dev. CoinGecko does not report a 52-week range, so cryptocurrencies do not show it.

### Performance
- **Idle:** while the dock is hidden, its widgets stop polling and its animations pause, and they catch up when it comes back. Playing media no longer refreshes every window once a second.
- **Windows and panels:** each window and each widget panel now loads only its own code, so panels open with less to load.
- **Icons:** the launcher, the sound popover and the apps list in settings use smaller icons, which take less memory.
- **AI usage:** the widget reads only what was added to your transcripts since the last refresh, instead of reading them all again every minute.
- **macOS:** the dock puts less load on the main thread while it waits for your cursor, and memory grows more slowly over long sessions.

### Fixes
- **macOS:** with auto-hide on and the dock left hidden for a while, clicking a button in a widget panel no longer goes to the app behind it, which used to close the panel and hide the dock.

## 0.25.0

### Dock profiles
- **New:** keep separate profiles, each with its own pinned apps, widgets, groups, dividers, order, launcher buttons and accent color. Your current dock becomes the first profile.
- **Switching:** scroll over the dock to go to the next or previous profile, one at a time. You can also switch from the dock's background menu. The **Volume** widget keeps its own scroll.
- **Settings:** the new **Profiles** tab creates, duplicates, renames, reorders and deletes profiles, and sets their icon and accent color. **Apps** and **Widgets** get an **Editing** selector when you have more than one profile.
- **Multiple monitors:** with the dock on all displays, turn on **One profile per monitor** so each dock switches on its own.

### Reminders widget
- **New look:** the tile and the panel now use the same glass style as the other widgets, with a color dot instead of a block of color and larger text. The wide tile also shows the position in the rotation, such as "1 of 4".

### Multiple monitors
- **Auto-hide:** extra docks now hide completely, instead of leaving their icons and border on screen. On macOS, each monitor's dock hides and reveals on its own.
- **Clicks:** apps open on the first click from an extra dock, and the main dock no longer slides up when that happens.
- **Panels:** widget panels open on the dock you clicked, not on the primary monitor.
- **Fit:** the dock shrinks its app icons to fit each monitor, down to 24 px, and they grow back when there is room. On macOS, a dock on the left or right edge no longer covers the menu bar.
- **Windows:** apps on the second display no longer get stuck without responding to clicks.
- **Linux:** **All displays** no longer leaves part of the desktop unable to receive clicks, or draws a second dock on the neighboring monitor.

### Fixes
- **Refresh:** **Refresh** in the GitHub and Market panels and **Sync now** in the GitHub settings now show a spinner while they run, so you can tell the click registered.

## 0.24.0

### Market widget
- **New widget:** the **Market** widget follows stocks, REITs and cryptocurrencies from brapi.dev on the dock. The square format shows one asset at a time, the wide one up to three, and clicking opens the full list with the day and 52-week ranges, volume and market cap.
- **Settings:** pick up to 12 assets in total. Without a key, the free brapi tier only answers PETR4, VALE3, MGLU3 and ITUB4. The optional key is stored in the system keychain and unlocks the other assets and cryptocurrencies.

### Reminders widget
- **New widget:** the **Reminders** widget shows short sticky notes on the dock, and rotates between them when there is more than one. Click it to create, edit, recolor and delete them.
- **Your files:** each reminder is an `.md` file in `Documents/Pier/Lembretes`, so you can also edit it outside Pier.

### Fixes
- **macOS:** clicking a running app with no open windows, such as Finder, now opens a window, as the native Dock does. Without Accessibility permission, clicking a frontmost app still hides it.
- **Settings:** the window no longer goes blank when your settings list a widget from a newer version of Pier. That widget stays saved, and if a tab fails to load, the other tabs keep working.

## 0.23.0

### All displays
- **Windows:** the **Show the dock on** choice in **Settings > General** has a new **All displays** option that puts a dock on every connected display. Each one reserves its own screen space, and plugging in or unplugging a display adds or removes its dock on its own. The option only shows up when more than one display is connected.

### Fixes
- **Appearance:** the glass opacity slider now also changes the popovers and the settings and what's new windows, not only the dock. They keep their usual offset from the dock, so text stays readable, and nothing changes at the default opacity.
- **Widgets:** the **Pull requests** widget and its popover use GitHub's pull request icon.

## 0.22.0

### Widget groups
- **Dock:** drag one widget onto another and hold until the outline turns solid to create a group card. The card shows up to four widgets in a 2×2 grid, with a **+N** badge when there are more, and the dock grows to fit it.
- **Group panel:** click the card to open every widget in the group at once. Each widget keeps its own controls, and the header has a button to ungroup.
- **Settings:** the **Widgets** tab lists your groups, with buttons to remove a widget, ungroup, and create a group from widgets already on the dock.

### GitHub counters
- **GitHub widgets:** the pull request and review widgets have a new **Icon** or **Number** choice in **Format in the dock**. **Icon** shows the icon next to the count and is the default. **Number** shows the count with a text label ("PRs" or "Reviews"). The vertical dock always shows the icon.

### Fixes
- **Sound:** the sound panel now labels the default output and the per-app outputs, and explains per-app routing when your system supports it. It also has more room for the app controls.
- **Sound:** the per-app volume sliders are easier to grab, and the output choices and notification badges are larger and easier to read.
- **Sound:** switching from one app's output list to another no longer moves the next button out from under the cursor before the click lands.
- **Dock:** the dot that asks you to finish setup or install an update is easier to hit, and its action shows on hover and keyboard focus. The sound panel explains the scroll and right-click volume gestures.
- **Accessibility:** screen readers now announce each dock widget control once, and each divider is a named button that opens its removal menu.
- **Widgets:** the GitHub counters show what they count, and the network widget names its function, not only the connection.

## 0.21.0

### Keyboard layout widget
- **Windows:** a new **Keyboard layout** widget shows the language code of the active layout (ENG, POR…), like the one in the Windows taskbar. Click it to list the installed layouts and switch between them. It is off by default, and it is hidden on macOS and Linux.

### Fixes
- **Windows:** if Pier is killed, for example from Task Manager, the taskbar now comes back on its own. Before, it stayed hidden until you ran `pier.exe --restore-taskbar`.
- **Dock:** when the cursor lands on an icon at once, as when the dock slides back up under it, the neighbors no longer grow past their final size and shrink back.
- **Dock:** the bar stays centered, inside the glass behind it, while magnification widens it during the reveal.

## 0.20.0

### Redesigned Appearance and feedback
- **Settings:** the **Appearance** tab has a new layout. The live preview sits on top, and the controls are in three cards of the same height: **Style** (material, opacity, reduced effects, icon size and accent color), **Dock** (position, width and panel height) and **Behavior** (auto-hide, magnification and running apps). Everything fits the default settings window without scrolling. The explanatory texts are gone, and the warnings about a system without glass and about **Never** hiding the dock stay. The preview now shows the dock position and the magnification, and the auto-hide mode **When an app is in use** is now called **Smart**.
- **Reporting a problem:** the dialog has a new look, with a notice that the report becomes a public GitHub issue and a **Cancel** button. After sending, a confirmation shows the created issue with its repository and number and a button to open it. When GitHub opens in the browser instead, the confirmation says so, and **Send another** starts a new report.

## 0.19.0

### Pokémon on your dock
- **AI agents:** the mascot that walks the dock while a session runs can now be a Pokémon instead of Clawd. In the **AI agents** widget options, pick **Mascot** and then the Pokémon. It gets a status dot that follows the lead session, it jumps when a session asks for permission, a click still opens the sessions, and the widget's dock icon follows your choice.
- **Pokémon widget:** pick up to 10 Pokémon instead of one. They all walk along the dock edge, each at its own pace, and the first one is the icon in the dock. Settings lists the ones you chose, with a button to remove each and a counter, and stops adding at 10. Your current Pokémon carries over.

## 0.18.0

### Updates that wait for you
- **Updates:** Pier no longer installs an update and restarts on its own. When a new version is out, a dot appears on the app launcher (or on the start button when the launcher is hidden), and **Update to x.y.z available** is added to the dock menus. Select either to open **Settings** > **General**, and then select **Install and restart**. The tray item still installs right away. **Check for updates automatically** now turns the background checks on or off.
- **macOS:** Pier is now signed with a fixed certificate, so macOS keeps the Accessibility, Screen Recording and system audio permissions between updates. After this update it asks for them one last time.

### First launch
- On a fresh install Pier no longer hides the Windows taskbar, the GNOME Dash or the macOS Dock right away. It opens **Settings** with a welcome card that asks first.
- While the GNOME extension or macOS Accessibility still needs setting up, an amber dot on the app launcher opens **Settings**, where the notice says what to do. Before, you could only see it by opening **Settings**.

### Fixes
- **Settings:** an unreadable config file is no longer replaced with the defaults. It is kept as `config.json.corrupt-<time>` and the previous save is restored. Saves are atomic, so an update or a crash in the middle of one can't leave a half-written file. If the settings can't load, the window shows an error and retries instead of staying blank, and a setting that fails to save goes back to its previous value.
- **Language:** errors from the system, like "no Wi-Fi interface", follow the interface language instead of always being in Portuguese. The iCal address placeholder, the clock widget description and the GNOME extension description are fixed too.
- **Windows:** an app entry with a malformed folder ID could break the app list. It is skipped now.

## 0.17.0

### Pokémon on your dock
A new **Pokémon** widget, in the new **Fun** group, shows the party menu icon of the Pokémon you pick, from PokeAPI. Search by name or number (#1 to #809, the ones that have a party icon). Like the AI sessions widget, it can sit in the dock as an icon, walk along the dock edge, or both. It faces the way it walks, with its feet on the edge, and it works alongside Clawd.

### Widgets
- **Settings:** the widget gallery lists the widgets in use first. Turning one on moves it to the end of the active ones, where it shows up in the dock.
- **Settings:** with **Clawd only** or **Walking only**, the widget card shows as on instead of off.

### Fixes
- **Sound:** on Linux (PulseAudio/PipeWire), outputs that aren't plugged in, like HDMI ports with nothing connected, are no longer listed, so you can't pick one and lose the sound.

## 0.16.0

### Fixes
- **Updates:** on Linux, **Install and restart** reopens Pier after installing the new version, instead of just closing it. On NixOS, an AppImage update restarts through `appimage-run`.
- **Sound:** each app's output selector opens inside the sound panel, so picking a device no longer closes the selector or the whole panel. It also works with the keyboard (arrows, Enter and Esc).
- **Dock:** clicking an app that isn't pinned no longer shuffles the open apps. They stay where they appeared, and newly opened apps go at the end.

## 0.15.0

### Notification badges on Windows
On Windows, the red badge on a dock icon now also counts the app's notifications in the Notification Center, and the badge that Store apps like WhatsApp put on the taskbar. It works for apps that don't show a count in the window title, such as Discord and Steam. When both are available, the dock shows the larger number.

### Fixes
- **Windows:** Store apps that don't set their ID on the window, like WhatsApp, show their real icon and are opened the same way as from the Start menu.

## 0.14.0

### Power modes and per-app audio
- **Battery:** the battery widget opens a panel with the active power profile and the Power save, Balanced and Performance modes your system supports. A mode that fails to apply is reported instead of showing as selected.
- **Sound:** on Linux (PulseAudio/PipeWire), each playing app shows its icon and its own output selector, so you can send one app to another device without moving the rest.

### Reports without a GitHub account
You can now send a bug report from Pier without connecting a GitHub account. It is opened as an issue for you.

### Settings in the dock
While **Settings** or **What's new** is open, Pier shows up as a running app: in the dock, and on macOS also in the system Dock and Cmd+Tab. Click it to bring the window back, even if other windows are covering it.

### Smoother dock
Hovering and magnifying icons is faster and lighter, and background updates from widgets no longer redraw the whole dock. **Settings** > **Appearance** has a new **Reduce visual effects** option that uses a solid background and drops the decorative shadows, for machines that struggle with the blur.

### More widget improvements
- **Clock:** clicking the date opens a month calendar with previous/next month and **Today**, instead of the notifications.
- **Bluetooth:** saved devices stay in the list even when Bluetooth is off, and you can turn it on, connect, and disconnect from the panel.
- **Network, Sound and Bluetooth:** the panel footers no longer repeat confusing connection details.
- **Dock icons** now match the artwork on the website, including the battery, media controls, volume, Wi-Fi, and calendar icons.

### Fixes
- **Windows:** with the dock always shown, fullscreen apps and videos hide it.
- **AI Agents:** Antigravity and other providers running inside T3 Code are detected.
- **Clawd:** the mascot stands on the dock on every screen edge, not only the bottom.
- **Dock:** the hover highlight of a magnified icon stays inside the bar.
- **System settings:** Bluetooth opens the right settings app on each Linux desktop, and a settings action that fails now shows an error you can retry.

## 0.13.0

### Unread counts on the dock
App icons now show a red badge with the unread count that apps and sites put at the start of the window title, like "(3) WhatsApp" or "[12] Inbox".
- The count adds up across the app's windows and stops at **99+**.
- The tooltip mentions the notifications, and screen readers read the count along with the app state.

### A clearer calendar
The calendar popover now has one focal point: your next event.
- The header shows the weekday, the date, and how many events are left.
- The next event is a neutral card with the event color as an accent bar, the status, title, time, and place on one line, and a progress bar while it is happening. **Join** takes the full width, and **Copy link** is an icon button.
- The rest of the day is a timeline with a colored rail, split into **Later today** and **Tomorrow** (dimmed). A free day shows a centered empty state.

### Fixes
- **AI Agents:** with opencode V2, the plugin failed to load and opencode sessions never showed up. Reinstall the plugin in the widget's options and restart opencode.
- **AI Agents:** Codex sessions started by an app server, such as T3 Code, are detected automatically from local lifecycle events, without hooks or a restart. Optional hooks still add the permission status.
- **Windows:** apps from the Microsoft Store, like WhatsApp, show their real icon instead of the generic Windows one. An icon that fails to load is now retried instead of cached forever.
- **Linux:** clicking an app in the AppImage works on NixOS again; launched apps no longer inherit the AppImage's bundled libraries.

## 0.12.0

### One widget for all your AI CLIs
The **Claude Agents** widget became **AI Agents** and now shows sessions from Claude Code, Codex, opencode, and Gemini CLI: running, asking for permission, with an error, or done.
- Each CLI has its own integration in **Settings** > **Widgets** > the widget's options. **Enable** installs the hooks (or the opencode plugin) and **Disable** removes them.
- Codex asks you to trust Pier's hooks with `/hooks`; opencode needs a restart to load the plugin.
- The list shows which CLI each session belongs to, and clicking a row still jumps to the terminal or IDE that started it. Your existing Claude Code setup keeps working, and **Reinstall** moves it to the shared hook.
- The widget only shares the provider, status, project folder, and time — never the conversation content.

## 0.11.0

### Claude Code on the dock
The new **Claude Agents** widget shows your Claude Code sessions: running, asking for permission, with an error, or done.
- Click it to jump to the terminal or IDE window that started the session. With more than one session, it opens a list to choose from.
- It needs the Claude Code hooks: in **Settings** > **Widgets**, open the widget's options and select **Enable** next to **Claude Code hooks**. Pier adds them to `~/.claude/settings.json`, and **Disable** removes them.

### Meet Clawd
Clawd, Claude's mascot, walks along the dock while a session runs. He jumps when a session needs permission and rests when everything is idle.
- **Show in dock**, in the widget's options, picks **Icon**, **Icon and Clawd**, or **Clawd only**.
- Click Clawd to open your sessions, as with the widget. He stops walking while the cursor is over him or the sessions list is open.
- He hides along with the dock when **Hide automatically** is on.

### Fixes
- After the dock hid and came back, the tooltip of the last app or widget you used could stay on screen, sometimes next to another one.
- **Windows:** when the system can't apply the Mica material, Settings and the What's new window now use the solid material instead of showing up see-through.

## 0.10.0

### The dock on another monitor
With more than one monitor, **Settings** > **General** > **Show the dock on** picks where the dock lives:
- **Main display**, as before.
- A specific monitor, by name. If it's disconnected, the dock moves to the main display and comes back when it's plugged in again.
- **Follow the cursor**: the dock moves to the monitor the pointer is on.

Popovers open on the dock's monitor, and on Windows maximized windows on that monitor make room for it. On macOS, with monitors of different scales (a Retina display and an external monitor), the dock sits in the right place and follows the pointer on either one.

> **GNOME:** to reserve space off the main display, and to follow the cursor on Wayland, the extension needs an update. In **Show the dock on**, select **Update the extension**, and then log out and log back in.

### The dock makes an entrance
When Pier starts and when the dock changes monitor, it slides onto the screen instead of popping in. When it changes monitor, it slides off the old screen first, and stays visible for a moment even with **Hide automatically** on. With **Reduce motion** on in the system, it just fades.

### Automatic updates
When there's a new version, Pier updates itself on launch, restarts, and shows what changed. To go back to installing updates by hand, turn off **Settings** > **General** > **Update automatically**. On Linux this applies to the AppImage; with the `.deb`, updates still come from the tray menu.

### Each app's volume on macOS
The sound popover now lists the apps playing audio on macOS 14.2 or later, each with its own volume slider and mute button, as on Windows and Linux.
- The first time you move a slider, macOS asks for the **System Audio Recording** permission: Pier routes that app's audio through itself to change its volume. Without the permission, the popover says so and shows a button that opens System Settings.
- Pier remembers each app's volume and applies it again when the app plays, even after Pier restarts.

### Settings
- **Import** and **Export**, in **General**, move your pinned apps, widgets and appearance to another computer in one file. The GitHub account and the calendar aren't included.
- **Reset everything** brings every setting back to the default, after asking. The GitHub account and the calendar stay connected.
- **Permissions**, under **System**, sums up what Pier has from the system. **Review** lists each permission, what it's for, and a button to grant it or open System Settings. On macOS: Accessibility, Screen Recording, Automation, Location and Bluetooth. On Windows: Location.

### Fixes
- The What's new window, which opens after an update, now shows up in front of other windows instead of behind them.

## 0.9.0

### A new app launcher
The launcher has a bigger search field and now splits your apps in two.
- **Pinned** shows the apps you pin to the launcher as a gallery, in the order you pinned them. These pins are separate from the dock's.
- **Installed apps** lists everything else by name. The search filters both.
- **Ctrl+P** (**⌘P** on macOS) pins or unpins the selected app. **Ctrl+K** (**⌘K**) or a right click shows more actions, like **Pin to dock**.
- The arrow keys move through the gallery and the list, and **Enter** opens the selected app.

### Fixes
- **Windows 11:** with the liquid glass material, the dock no longer turns white when you move the pointer over it, and its rounded corners no longer show a square edge. The same goes for the popovers and the window previews.

## 0.8.1

### Fixes
- **Windows:** after moving the pointer over the dock icons for a while, the dock could stop reacting and let the mouse reach the window behind it. Pier now notices when this happens and makes the dock respond again right away.

## 0.8.0

### Choose where the dock sits
**Settings** > **Appearance** > **Position** puts the dock on the **Bottom** (as before), **Top**, **Left** or **Right** edge of the screen.
- On the sides the bar stands as a column. Wide widgets switch to their compact size, and the tooltips and window previews open to the side.
- On Windows, on Linux with X11 and on GNOME, maximized windows make room for the dock on any edge. On macOS the dock moves, but the system still doesn't let apps reserve screen space.

> **GNOME:** the top and side edges need the new version of the Pier extension. Open **Settings**, reinstall the extension, and then log out and log back in. With the old one, only the bottom edge reserves space.

### Better window previews
Hover an app with more than one window and the previews strip now matches the rest of the dock.
- It has the same glass as the popovers.
- On macOS the cards highlight on hover and show the close button.
- Each card shows a picture of the window on macOS (14 or later) and on Windows, not just the app icon. On macOS this needs the **Screen Recording** permission, which Pier asks for the first time the previews open. Minimized windows still show the app icon.
- The strip closes as soon as the pointer leaves it and the app's icon, for example when you move to another icon.
- The dock no longer flickers when the strip opens or closes.

### Paired Bluetooth devices
The Bluetooth popover now lists every paired device, not just the connected ones, under **Connected** and **Paired**.
- Click a paired device to connect it, and use **Disconnect** on a connected one.
- On Windows, clicking a device opens the Bluetooth settings, because Windows doesn't let apps connect to headphones and keyboards.

### What's new after updating
After Pier updates, a window shows what changed in the new version, once. Open it again any time in **Settings** > **General** > **What's new**.

### Fixes
- **macOS:** the **Allow** button in the Wi-Fi popover now shows the Location prompt, so the networks nearby show up. Before, clicking it did nothing.
- With **Hide automatically** on, the dock hides as soon as the pointer moves past the icons, instead of a long way above them, and waits a little less before hiding.

## 0.7.0

### KDE Plasma support
Pier now runs on KDE Plasma without any manual setup.
- **Plasma on X11:** the dock lists, focuses, minimizes and closes windows, reserves screen space, and the glass material blurs with KWin. No extension to install.
- **Plasma on Wayland:** the dock lists the windows of X11 apps. Settings explains that native Wayland windows aren't listed yet.
- **AppImage:** on the first launch, Pier adds itself to the app menu with its icon, so you no longer have to write a menu entry by hand. An existing entry is never touched.

### Window previews on hover
Hover an app with more than one window to see one card per window above the dock, with the window title and a close button. Click a card to focus that window.
- On Linux with X11, each card shows a thumbnail of the window. On Windows, macOS and GNOME, the card shows the app icon for now.
- Apps with a single window keep the click to show or hide it.

### Volume popover
Clicking the volume widget opens a popover with:
- the master volume and a mute button;
- the output devices, to switch to another one with one click;
- the volume of each app that is playing audio (Windows and Linux).

Scrolling and right-clicking the widget still adjust and mute the volume.

### Wi-Fi popover
Clicking the network widget opens a popover with the current network and the networks nearby.
- Connect to a saved or open network with one click, or type the password of a new one right in its row.
- Disconnect, and turn Wi-Fi on or off when the system allows it.
- On macOS 14+ and Windows 11 24H2, the system only reveals network names to apps with Location access. The popover asks for it when needed.

### App launcher
A new **App launcher** item in the dock opens a panel with every installed app.
- Type to search (case and accents are ignored), use the arrow keys to move and **Enter** to open.
- Right-click an app to pin it to the dock.
- It's off by default. Turn it on in **Settings** > **Apps** > **Show the app launcher**.

### AI usage widget with Codex CLI
The Claude Code usage widget is now **AI usage** and also reads **Codex CLI**. Choose the AI in **Settings** > **Widgets** > **AI usage**, or leave it on **Automatic**, which shows the AI you used most recently.
- The panel shows one bar per limit window the AI reports, and the tooltip names the AI the numbers come from.
- Everything is read from local files. Nothing goes over the network, and only the usage numbers are read, never your conversations.
- Your existing widget and its settings carry over automatically.

### Show desktop widget
A new **Desktop** widget minimizes every window with one click and brings them back on the next one, like the corner button of the Windows taskbar. It works on Windows, macOS, Linux with X11, GNOME and KDE Plasma. Turn it on in **Settings** > **Widgets**.

> **GNOME:** this widget needs the new version of the Pier extension. Open **Settings**, reinstall the extension, and then log out and log back in.

### Panel height
**Settings** > **Appearance** > **Panel height** sets the height of the bar: **Automatic** (as before) or a custom height in pixels. The screen space the dock reserves follows the new height, and the app icons stay centered in the bar.

### Number format for the contributions widget
The GitHub contributions widget has a new **Number** format that shows only this year's total, without the graph.

### Report a problem from Settings
**Settings** > **General** now has **Report a problem** and **Suggest a feature**.
- Bug reports include your system details and, if you choose, Pier's recent logs, which you can review and edit before sending.
- With a GitHub account connected to Pier, the issue is created directly. Otherwise, the form opens in your browser already filled in.
- Pier now keeps a log file, so problems are easier to track down.
