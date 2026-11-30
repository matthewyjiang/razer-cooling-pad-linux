//! Everything outside the window: sysfs temperatures, the daemon's systemd user service, and
//! config changes, which go through `razer-coolingpad` so the CLI stays the one place that
//! validates configs and decides where they're written. The daemon runs as this user and
//! reloads its config when the file changes, so nothing here needs root.

use crate::model::Config;
use std::path::PathBuf;
use std::process::Command;

pub const SERVICE: &str = "razer-coolingpad.service";
/// The packaged default the daemon runs until the user writes their own config.
const SYSTEM_CONFIG: &str = "/etc/razer-coolingpad-linux/config.json";
const DEFAULT_CURVES: &str = "/usr/share/razer-coolingpad-linux/curves";

/// The config the daemon runs, resolved as the CLI does: the user's
/// (`$XDG_CONFIG_HOME/razer-coolingpad-linux/config.json`) once it exists, else the system
/// default. `RAZER_COOLINGPAD_CONFIG` overrides it for development, as the CLI's `-c` does.
pub fn config_path() -> PathBuf {
    if let Some(path) = std::env::var_os("RAZER_COOLINGPAD_CONFIG") {
        return path.into();
    }
    let user = config_home().map(|base| base.join("razer-coolingpad-linux/config.json"));
    user.filter(|p| p.exists()).unwrap_or_else(|| SYSTEM_CONFIG.into())
}

/// `$XDG_CONFIG_HOME`, else `~/.config`.
fn config_home() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::home_dir().map(|home| home.join(".config")))
}

/// The XDG autostart entry that starts the GUI in the tray at login.
fn autostart_path() -> Option<PathBuf> {
    config_home().map(|base| base.join("autostart/razer-coolingpad-gui.desktop"))
}

const AUTOSTART: &str = "[Desktop Entry]
Type=Application
Name=Cooling Pad
Comment=Fan curve controller in the system tray
Exec=razer-coolingpad-gui --tray
Icon=razer-coolingpad-gui
Terminal=false
";

/// Whether the autostart entry exists and isn't switched off (desktop settings panels disable
/// an entry in place with `Hidden=true` or `X-GNOME-Autostart-enabled=false`).
pub fn autostart() -> bool {
    let Some(entry) = autostart_path().and_then(|p| std::fs::read_to_string(p).ok()) else { return false };
    !entry.lines().map(str::trim).any(|l| l == "Hidden=true" || l == "X-GNOME-Autostart-enabled=false")
}

/// Add or remove the autostart entry.
pub fn set_autostart(on: bool) -> Result<(), String> {
    let path = autostart_path().ok_or("no home directory for the autostart entry")?;
    let result = if on {
        path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&path, AUTOSTART))
    } else {
        std::fs::remove_file(&path).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) })
    };
    result.map_err(|e| format!("{}: {e}", path.display()))
}

/// Whether a tray host (a panel or bar that shows StatusNotifierItems) runs, so closing the
/// window can leave the app in the tray rather than nowhere.
pub fn tray_host() -> bool {
    let out = Command::new("busctl")
        .args(["--user", "get-property", "org.kde.StatusNotifierWatcher", "/StatusNotifierWatcher"])
        .args(["org.kde.StatusNotifierWatcher", "IsStatusNotifierHostRegistered"])
        .output();
    out.is_ok_and(|o| o.status.success() && String::from_utf8_lossy(&o.stdout).trim() == "b true")
}

/// The presets the CLI uses: those next to it in a checkout, else the packaged ones.
pub fn curve_dir() -> PathBuf {
    let checkout = cli_path().with_file_name("curves");
    if checkout.is_dir() { checkout } else { DEFAULT_CURVES.into() }
}

/// The CLI to run. `RAZER_COOLINGPAD_CLI` overrides it for development.
fn cli_path() -> PathBuf {
    std::env::var_os("RAZER_COOLINGPAD_CLI").map_or_else(|| "/usr/bin/razer-coolingpad".into(), PathBuf::from)
}

/// Every `/sys/class/thermal/thermal_zone*/temp`, as the daemon's `"sensors": "auto"` uses.
pub fn thermal_zones() -> Vec<String> {
    let Ok(entries) = std::fs::read_dir("/sys/class/thermal") else { return Vec::new() };
    let mut zones: Vec<String> = entries
        .filter_map(|e| {
            let dir = e.ok()?.path();
            let name = dir.file_name()?.to_str()?;
            let temp = dir.join("temp");
            (name.starts_with("thermal_zone") && temp.exists()).then(|| temp.to_string_lossy().into_owned())
        })
        .collect();
    zones.sort();
    zones
}

/// Hottest reading across `paths` in °C, or `None` when none can be read.
pub fn max_temp(paths: &[String]) -> Option<f32> {
    paths
        .iter()
        .filter_map(|p| std::fs::read_to_string(p).ok()?.trim().parse::<f32>().ok())
        .map(|milli| milli / 1000.0)
        .reduce(f32::max)
}

/// What `systemctl --user is-active` says about the daemon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Service {
    Active,
    /// Starting, or waiting to restart after a failure (as it does while the pad is unplugged).
    Activating,
    /// Inactive or failed.
    Stopped,
}

pub fn service() -> Service {
    let out = Command::new("systemctl").args(["--user", "is-active", SERVICE]).output();
    match out.as_ref().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned()).as_deref() {
        Ok("active" | "reloading" | "refreshing") => Service::Active,
        Ok("activating") => Service::Activating,
        _ => Service::Stopped,
    }
}

/// Whether the pad (USB 1532:0f43) is plugged in: its HID nodes appear in sysfs as
/// `BUS:1532:0F43.N`.
pub fn pad_connected() -> bool {
    let Ok(entries) = std::fs::read_dir("/sys/bus/hid/devices") else { return false };
    entries.filter_map(Result::ok).any(|e| e.file_name().to_string_lossy().to_ascii_uppercase().contains(":1532:0F43."))
}

/// A change to the daemon or what it runs.
pub enum Action {
    /// `razer-coolingpad preset set NAME`, so `preset current` still names it.
    Preset(String),
    /// `razer-coolingpad apply-config -` for an edited curve, the JSON on stdin.
    Config(Config),
    /// `systemctl --user enable --now` the daemon.
    StartService,
}

/// Carry out `action` (blocking: call it off the UI thread). Ok holds a short success
/// message; Err a one-line reason.
pub fn run(action: Action) -> Result<String, String> {
    let mut stdin = None;
    let cmd = match &action {
        Action::StartService => {
            let mut cmd = Command::new("systemctl");
            cmd.args(["--user", "enable", "--now", SERVICE]);
            cmd
        }
        Action::Preset(name) => {
            let mut cmd = cli();
            cmd.args(["preset", "set", name]);
            cmd
        }
        Action::Config(config) => {
            let json = serde_json::to_string_pretty(config).map_err(|e| e.to_string())?;
            stdin = Some(json + "\n");
            let mut cmd = cli();
            cmd.args(["apply-config", "-"]);
            cmd
        }
    };
    let program = cmd.get_program().to_string_lossy().into_owned();
    let out = spawn_with_stdin(cmd, stdin).map_err(|e| format!("couldn't run {program}: {e}"))?;
    if !out.status.success() {
        return Err(failure_reason(&String::from_utf8_lossy(&out.stderr)));
    }
    Ok(match action {
        Action::StartService => "Service started".into(),
        // The daemon notices the new file within one poll interval.
        _ if service() == Service::Active => "Applied".into(),
        _ => "Saved. Start the service to apply it".into(),
    })
}

/// The CLI and, when overridden, its `-c` config path.
fn cli() -> Command {
    let mut cmd = Command::new(cli_path());
    if let Some(path) = std::env::var_os("RAZER_COOLINGPAD_CONFIG") {
        cmd.arg("-c").arg(path);
    }
    cmd
}

fn spawn_with_stdin(mut cmd: Command, input: Option<String>) -> std::io::Result<std::process::Output> {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = cmd
        .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    if let (Some(input), Some(mut pipe)) = (input, child.stdin.take()) {
        // A CLI that fails before reading closes the pipe early; its stderr says why.
        let _ = pipe.write_all(input.as_bytes());
    }
    child.wait_with_output()
}

/// The line of a failed command's stderr worth showing: the last `Error…` line (the CLI's own
/// errors) or else the last line (systemctl's reason, a traceback's exception).
fn failure_reason(stderr: &str) -> String {
    let lines = || stderr.lines().map(str::trim).filter(|l| !l.is_empty());
    let line = lines().rfind(|l| l.starts_with("Error")).or_else(|| lines().next_back());
    line.unwrap_or("Failed").trim_start_matches("Error: ").to_owned()
}

#[cfg(test)]
mod tests {
    use super::failure_reason;

    #[test]
    fn shows_the_error_line_rather_than_trailing_noise() {
        assert_eq!(failure_reason("Error: unknown preset: loud\n"), "unknown preset: loud");
        assert_eq!(failure_reason("Traceback (most recent call last):\n  ...\nKeyError: 'percent'\n"), "KeyError: 'percent'");
        assert_eq!(failure_reason("Failed to enable unit: Unit file razer-coolingpad.service does not exist.\n"),
            "Failed to enable unit: Unit file razer-coolingpad.service does not exist.");
    }
}
