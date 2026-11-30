# Razer Cooling Pad Linux

Control the Razer Laptop Cooling Pad (`1532:0f43`) directly from Linux with a temperature-driven fan curve.

This project talks to the pad over HID, so you can run custom curves without Razer Synapse. The HID protocol is based on the reverse-engineering work from [FanControl.RazerCoolingPadPlugin](https://github.com/Benson5650/FanControl.RazerCoolingPadPlugin).

## Features

- Configurable fan curves with linear interpolation between points
- Automatic thermal zone discovery from `/sys/class/thermal`
- Temperature hysteresis to reduce unnecessary fan step-downs
- Automatic reconnect after unplug/replug
- Clean shutdown that releases control back to the pad
- Runs as your user: no root for the daemon, presets, or the GUI
- Picks up config changes live, without a restart
- Included Arch and Fedora package files, systemd user service, and preset management
- Optional desktop GUI: live temperature, preset picker, and a draggable curve editor

## Hardware

| Device | USB ID | Tested firmware |
| --- | --- | --- |
| Razer Laptop Cooling Pad | `1532:0f43` | `v1.10.00_r1` |

Fan speed range: `500` to `3200` RPM in `50` RPM steps.

## Install

### Arch Linux

```bash
sudo pacman -S --needed base-devel
makepkg -si
```

That installs:

- `razer-coolingpad` to `/usr/bin/razer-coolingpad`
- the user service to `/usr/lib/systemd/user/razer-coolingpad.service`
- the udev rule to `/usr/lib/udev/rules.d/70-razer-coolingpad.rules`
- the default config to `/etc/razer-coolingpad-linux/config.json`
- preset curves to `/usr/share/razer-coolingpad-linux/curves/`

Enable the service for your user after install (no sudo):

```bash
systemctl --user enable --now razer-coolingpad.service
```

### Fedora

```bash
sudo dnf config-manager addrepo --from-repofile=https://repo.matthewyjiang.com/mjiang-extras.repo
sudo dnf install razer-coolingpad-linux
```

The RPM installs the same files as the Arch package. Enable the service for your user after install:

```bash
systemctl --user enable --now razer-coolingpad.service
```

### Upgrading from a system service

Earlier releases ran the daemon as a root system service. Upgrading the package stops and disables it; enable the user service in its place with the command above. A config you edited in `/etc/razer-coolingpad-linux/config.json` keeps working: the daemon reads it until you write your own. If you installed the old udev rule by hand, remove `/etc/udev/rules.d/99-razer-coolingpad.rules`: it made the pad writable by every user.

### From source

```bash
git clone https://github.com/matthewyjiang/razer-cooling-pad-linux.git
cd razer-cooling-pad-linux
uv sync
```

Run commands in the project environment with `uv run`:

```bash
uv run razer-coolingpad sensors
uv run razer-coolingpad
```

### System dependency

`hidapi` also needs the system library:

```bash
# Arch / Manjaro
sudo pacman -S hidapi

# Debian / Ubuntu
sudo apt install libhidapi-hidraw0

# Fedora
sudo dnf install hidapi
```

## Permissions

Nothing runs as root. The udev rule tags the pad `uaccess`, so whoever is logged in at the seat can open it, and thermal sensors are readable by everyone. The daemon runs as a systemd user service while you're logged in; before that, the pad runs its own default speed. With fast user switching, a daemon that already has the pad open keeps it, so enable the service for one user only.

The Arch and Fedora packages install the rule automatically. If the pad was already connected, unplug and replug it after installing. For manual installs, install the rule once (`uaccess` only works in rules ordered before `73-seat-late.rules`, hence the `70-` name):

```bash
sudo install -Dm644 70-razer-coolingpad.rules /etc/udev/rules.d/70-razer-coolingpad.rules
sudo udevadm control --reload-rules
sudo udevadm trigger
```

## GUI

`razer-coolingpad-gui` is a small window for the running service. It shows the current temperature and fan speed, switches presets, and lets you drag the curve points. **Apply** runs `razer-coolingpad apply-config` (or `preset set`), which validates the curve and writes your config, `~/.config/razer-coolingpad-linux/config.json`; the daemon picks it up within one poll interval. No password prompt. If the service is stopped, **Start** next to its status enables and starts it.

It also puts an icon in the system tray: the fan curve, tinted by the current temperature. Its menu shows the temperature and fan speed, switches presets, starts the service when it's stopped, and toggles **Start at login**, which adds an autostart entry that runs `razer-coolingpad-gui --tray` (tray only, no window). Clicking the icon opens the window, and closing the window leaves the app in the tray; **Quit** in the menu exits. Launching the app again while it runs brings up the running one's window. The tray needs a panel that shows StatusNotifierItems (KDE, waybar and most bars; GNOME needs the AppIndicator extension); without one, closing the window quits.

It ships as its own package so the CLI stays a dependency-free Python script:

```bash
# Arch (from a checkout)
cd gui/arch && makepkg -si

# Fedora
sudo dnf install razer-coolingpad-linux-gui
```

The GUI is built with [Rune](https://github.com/anomalyco/rune) and needs Rust 1.99+ plus the Wayland and xkbcommon headers (`wayland-devel libxkbcommon-devel` on Fedora). To run it from the root of a checkout against the in-tree CLI, which both take presets from `curves/`:

```bash
RAZER_COOLINGPAD_CLI="$PWD/razer-coolingpad" cargo run --manifest-path gui/Cargo.toml
```

`RAZER_COOLINGPAD_CONFIG=path/to/config.json` points the GUI, and the CLI it runs, at another config file; run the daemon on the same file with `./razer-coolingpad -c path/to/config.json -v` to see it react.

## Usage

### Common commands

```bash
# Run the fan curve service in the foreground
razer-coolingpad

# List thermal zones
razer-coolingpad sensors

# Show current temperature, fan RPM, and active curve
razer-coolingpad status

# Run with the packaged balanced preset
razer-coolingpad -c /usr/share/razer-coolingpad-linux/curves/balanced.json -v

# Set a fixed RPM
razer-coolingpad set-rpm 2000

# Release control back to the pad
razer-coolingpad off

# Generate a starter config
razer-coolingpad generate-config > my-curve.json

# Manage presets
razer-coolingpad preset list
razer-coolingpad preset current
razer-coolingpad preset status
razer-coolingpad preset set balanced
```

### Global options

| Flag | Description |
| --- | --- |
| `-c`, `--config FILE` | Path to a JSON config |
| `--interval SEC` | Poll interval in seconds |
| `--sensor PATH` | Thermal sensor path; repeat to use more than one |
| `--hysteresis DEG` | Degrees C required before lowering fan speed |
| `-v`, `--verbose` | Print temperature and RPM each cycle |

### Subcommands

| Command | Description |
| --- | --- |
| `sensors` | Print detected thermal zones |
| `status` | Print current temperature, curve target, reported RPM, and active curve |
| `set-rpm RPM` | Set a fixed speed and exit |
| `off` | Release control and exit |
| `generate-config` | Print a sample JSON config |
| `apply-config FILE` | Validate a config (`-` for stdin) and install it as your config |
| `preset list` | List available presets |
| `preset current` | Show the active preset |
| `preset status` | Show live status using the active preset config |
| `preset set NAME` | Copy a preset into your config |

## Presets

Included presets live in `curves/` and are installed to `/usr/share/razer-coolingpad-linux/curves/`.

```bash
razer-coolingpad preset list
razer-coolingpad preset current
razer-coolingpad preset status
razer-coolingpad preset set balanced
```

### `silent.json`

Quiet first. Fans stay off until `65C`.

| Temp | Fan % | Approx RPM |
| --- | --- | --- |
| `<=65C` | `0` | `500` |
| `75C` | `15` | `900` |
| `85C` | `40` | `1600` |
| `>=95C` | `70` | `2400` |

### `balanced.json`

General-purpose preset.

| Temp | Fan % | Approx RPM |
| --- | --- | --- |
| `<=55C` | `0` | `500` |
| `65C` | `25` | `1175` |
| `75C` | `55` | `1950` |
| `85C` | `80` | `2650` |
| `>=90C` | `100` | `3200` |

### `performance.json`

Starts earlier and ramps harder.

| Temp | Fan % | Approx RPM |
| --- | --- | --- |
| `<=45C` | `10` | `770` |
| `55C` | `35` | `1450` |
| `65C` | `60` | `2100` |
| `75C` | `85` | `2800` |
| `>=80C` | `100` | `3200` |

## Config format

```json
{
  "curve": [
    { "temp": 55, "percent": 0 },
    { "temp": 65, "percent": 25 },
    { "temp": 75, "percent": 55 },
    { "temp": 85, "percent": 80 },
    { "temp": 90, "percent": 100 }
  ],
  "interval": 3,
  "hysteresis": 2,
  "sensors": "auto"
}
```

| Field | Description |
| --- | --- |
| `curve` | List of `{temp, percent}` points used for linear interpolation |
| `interval` | Polling interval in seconds |
| `hysteresis` | Degrees C required before lowering fan speed |
| `sensors` | `"auto"` or an array of sysfs temperature paths |

## Config location

The daemon and every command read the first of:

1. `--config FILE`
2. `~/.config/razer-coolingpad-linux/config.json` (`$XDG_CONFIG_HOME` if set), which `preset set`, `apply-config` and the GUI write
3. `/etc/razer-coolingpad-linux/config.json`, the packaged default
4. the built-in curve

The daemon checks its config file every poll interval and reloads it when it changes, and logs which file it uses at startup. A file that fails to parse is reported in the journal and the previous config stays in use.

The service gets its environment from the systemd user manager, not your shell. If you set `XDG_CONFIG_HOME` in a shell profile, also set it in `~/.config/environment.d/` so the daemon reads the same file.

## systemd service

```bash
systemctl --user enable --now razer-coolingpad.service
systemctl --user status razer-coolingpad.service
journalctl --user -u razer-coolingpad.service -f
```

## Troubleshooting

### Device not found

- Check that `lsusb` shows `1532:0f43`
- Make sure the udev rule is installed and you are logged in at the seat (`getfacl /dev/hidrawN` should list your user)
- Close other software that may have claimed the device

### No temperatures available

- Run `razer-coolingpad sensors`
- Pass one or more explicit `--sensor` paths if auto-detection is not suitable

### Fans do not seem to change much

- The device only accepts `50` RPM increments
- Use `-v` to see the commanded RPM over time

## License

MIT
