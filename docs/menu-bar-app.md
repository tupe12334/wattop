# Menu-bar app

The menu-bar app shows live power stats in the macOS menu bar. It has no window.

- [app/src/bar.rs](../app/src/bar.rs) decides every word and number.
- [app/swift/StatusBar.swift](../app/swift/StatusBar.swift) draws the item and the menu with AppKit. Tauri's own tray takes only a plain title, so it cannot hold a fixed width.
- [app/src/main.rs](../app/src/main.rs) reads the power once per second and handles the clicks.

Install steps are in [Install](install.md).

## What the menu bar shows

Pick one of three views in **Show in Menu Bar**. The first is the default.

| View | Answers | Example while charging |
| --- | --- | --- |
| **Time Remaining** | How long until the battery is full or empty? | bolt, `1:24` |
| **Battery Flow** | Does the battery gain or lose power, and how fast? | battery gauge, `+16 W` |
| **Input and Load** | Does the charger keep up with the Mac? | plug `58 W`, laptop `42 W` |

Each view keeps one width, so the items next to it do not move. The symbols have one color, and macOS tints them for a light, dark or selected menu bar.

- **Time Remaining** shows the charge, such as `80%`, when the charger is connected but the battery is not charging.
- A warning symbol means that the charger is too weak: the Mac uses more than it gives, so the battery drains. A full battery shows it only after a steady drain, because it also covers short load peaks on a good charger. See `STEADY_DRAIN` in [app/src/bar.rs](../app/src/bar.rs).
- A `—` means that there is no value yet, such as before macOS has a time estimate.
- A question mark means that the app cannot read the power. The menu shows a short message. The cause goes to the log file `~/Library/Application Support/io.github.tupe12334.wattop/wattop.log`, also after a Finder or login launch.

## The menu

![Opening the menu and switching between the three views](media/menu.gif)

- **Summary:** the state, the charge and the time at the top. Below it: the Input, Load and Battery Flow columns, then the detail rows: the adapter, its port, the temperature and Low Power Mode. The summary updates while the menu is open.
- **Open Terminal Dashboard:** opens the terminal dashboard. See [Open the terminal dashboard](#open-the-terminal-dashboard).
- **Show in Menu Bar:** a submenu with the three views. A check mark shows the current one. The app remembers your choice.
- **Launch at Login:** a check item. See [Launch at login](#launch-at-login).
- **Install Command-Line Tool:** links the bundled `wattop` to `~/.local/bin/wattop`. A line below it then shows the result. See `install()` in [app/src/cli_link.rs](../app/src/cli_link.rs).
- **Quit Wattop:** quits the app.

Text below **Launch at Login** names each menu action that failed: the login item, a view that the app cannot save, a dashboard that does not open, or an internal error. Each line ends with a code, such as `[SAVE_PRESET]`. The log file has the same code with the cause. Other failures go only to the log file.

## Launch at login

The app uses `tauri-plugin-autostart` with the `LaunchAgent` launcher. The check item turns the login item on and off. See `on_menu()` in [app/src/main.rs](../app/src/main.rs).

## Open the terminal dashboard

The item looks for a `wattop` binary next to the app executable.

- If the binary exists, the item opens it in iTerm2.
- If not, the item runs `wattop` from `PATH` in Terminal.

See `open_dashboard()` in [app/src/main.rs](../app/src/main.rs).

## Desktop widget

The app bundles the **Power Flow** desktop widget. The app also tells macOS when to reload it. See [Desktop widget](widget.md#when-the-widget-reloads).

## Watchdog

If the sampling loop sends no tick for 60 seconds, the app starts a new copy of itself and exits. See `restart_app()` in [app/src/main.rs](../app/src/main.rs).

## Quit

The **Quit Wattop** item calls `app.exit(0)`. The app keeps running when no window exists. It uses the accessory activation policy, so it has no Dock icon.
