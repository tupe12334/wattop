# wattop

A terminal power dashboard for macOS laptops, styled like a hybrid car's energy monitor.

It shows where your watts go: from the charger, into the system and in or out of the battery. It updates live.

https://github.com/user-attachments/assets/0018b7c2-0a43-4c86-a68d-0b52e93f5c55

![The wattop dashboard: energy flow, ports, battery, power readouts, history graph and top power users](docs/media/dashboard.png)

- **Energy flow:** animated flow between CHARGER, SYSTEM and BATTERY.
- **Battery cell:** the charge level and the state: CHARGING, HOLDING or DISCHARGING.
- **Readouts:** input, load, net battery watts, charger rating, temperature and time left.
- **Port out:** shows a USB-C port that powers a device, such as a phone, and its watts.
- **Low Power Mode:** shows whether macOS Low Power Mode is on, in the dashboard and the app's menu.
- **Warning:** shows when the charger is too weak for the load.
- **History:** a 5-minute graph of input, load and battery watts.
- **Top power users:** the processes that use the most CPU.

## Install

- Download the `.dmg` from [Releases](https://github.com/tupe12334/wattop/releases/latest) and drag Wattop to Applications.
- `cargo install wattop && wattop install-app`
- `cargo install --git https://github.com/tupe12334/wattop wattop && wattop install-app`

Full guide, first launch of the unsigned app, updating and uninstalling: [docs/install.md](docs/install.md).

## Usage

Run `wattop`. Press `q` or `Esc` to quit.

## Limits

The port outline draws only for Mac16,1. The menu-bar app builds for Apple Silicon only.

## How it works

wattop reads power from the SMC and the IORegistry once per second. It needs no root access. It works only on Apple laptops.

See [docs/how-it-works.md](docs/how-it-works.md).

## Menu bar app

Wattop also runs as a menu-bar app. Pick what it shows in the menu bar: the time remaining, the battery flow, or the input and load watts. Click it for all the readings. It has no window.

![The three menu-bar views while charging: Time Remaining, Battery Flow, and Input and Load](docs/media/menu-bar.png)

See [docs/menu-bar-app.md](docs/menu-bar-app.md). To build it from source, see [Install: build from source](docs/install.md#path-4-build-from-source).

## Desktop widget

The app also adds a desktop widget named **Power Flow**. It draws the energy flow between the charger, the battery and the system as a loop, like the energy monitor of a hybrid car. It needs macOS 14 or later.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/media/widget-dark.png">
  <img alt="The Power Flow widget: charging in the medium size, then on battery and powering a device in the small size" src="docs/media/widget-light.png">
</picture>

- **Flow:** a lit leg shows where power moves, green from a charger and orange from the battery. Its width follows the watts, and pulses run the way the power moves.
- **Net gain or loss:** the background turns green while the battery gains and orange while it loses.
- **Sizes:** small and medium. macOS draws the glass, dimmed, clear and tinted styles.
- **Battery friendly:** it reloads only while a widget is on screen.

See [docs/widget.md](docs/widget.md).

## Releases

Every merge with a releasable change (`feat`, `fix`, or a breaking change) reaches a release without a manual step. Any push to `main` merges the open release pull request. Runs queue one after another, because of the concurrency group `release`.

1. Give the pull request a conventional title, such as `feat: ...` or `fix: ...`. The squash merge keeps it as the commit message.
2. Merge it to `main`. One workflow run starts.
3. In that run, release-please opens the release pull request and the job merges it at once. The release pull request waits for no CI, because it changes only the version and the changelog.
4. In the same run, release-please tags the version. The run publishes the crate and the macOS app.

If a run tags a release and also opens a new release pull request, that pull request merges on the next push to `main`.

If a release pull request is merged but not tagged, the run fails with an error. The next push to `main` tags it.

If `main` gets a ruleset or branch protection later, add GitHub Actions as a bypass actor. The release run merges the release pull request with `GITHUB_TOKEN`, and no check runs on it.

Details: [docs/releasing.md](docs/releasing.md).

## Docs

- [Install](docs/install.md)
- [How it works](docs/how-it-works.md)
- [Menu-bar app](docs/menu-bar-app.md)
- [Desktop widget](docs/widget.md)
- [Releasing](docs/releasing.md)
- [Contributing](CONTRIBUTING.md)

## See also

- [moadim](https://moadim.io/): loop engineering. Build, schedule and run agent loops.

## License

MIT
