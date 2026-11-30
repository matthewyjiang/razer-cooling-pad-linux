//! The system tray icon: the fan curve tinted by the current temperature, a tooltip with the
//! readout, and a menu to switch presets, start the daemon, start at login, open the window
//! or quit. A primary click opens the window. The state stays in `State`; `sync` mirrors it
//! onto the tray after each change, sending only what differs.

use crate::system;
use crate::{State, Status, fan_rpm, heat, title_case};
use rune::{AppHandle, Tray, TrayEvent, TrayIcon, TrayItem, TraySpec};

/// Icon pixels per side: crisp at a 32 px panel slot on a 2× display.
const SIZE: u32 = 64;
/// The app icon's curve (`razer-coolingpad-gui.svg`), in its 128-unit viewbox.
const CURVE: [(f32, f32); 5] = [(24.0, 92.0), (50.0, 92.0), (72.0, 62.0), (90.0, 40.0), (104.0, 40.0)];

/// The live tray and what it shows now.
pub struct Shown {
    tray: Tray,
    menu: Vec<TrayItem>,
    tooltip: String,
    /// The icon's colour key: the whole degree it's tinted for, `None` for grey.
    icon: Option<i32>,
}

/// Puts the icon in the tray. `None` (with the reason on stderr) when there's no session bus.
pub fn spawn(app: AppHandle<State>) -> Option<Shown> {
    let spec = TraySpec::new("razer-coolingpad-gui", "Cooling Pad", icon(None)).tooltip("Cooling Pad");
    let on_event = move |event| match event {
        TrayEvent::Activate { token: Some(token) } => app.activate(token),
        TrayEvent::Activate { token: None } => app.open(),
        TrayEvent::Menu(id) => match id.as_str() {
            "open" => app.open(),
            "quit" => app.quit(),
            _ => app.update(move |s, _| pick(s, &id)),
        },
        _ => {}
    };
    match Tray::new(spec, on_event) {
        Ok(tray) => Some(Shown { tray, menu: Vec::new(), tooltip: String::new(), icon: None }),
        Err(e) => {
            eprintln!("razer-coolingpad-gui: no tray icon: {e}");
            None
        }
    }
}

/// Mirror `s` onto the tray, if there is one.
pub fn sync(s: &mut State) {
    let (menu, tooltip, key) = (menu(s), tooltip(s), icon_key(s));
    let Some(shown) = &mut s.tray else { return };
    if menu != shown.menu {
        shown.tray.set_menu(menu.clone());
        shown.menu = menu;
    }
    if tooltip != shown.tooltip {
        shown.tray.set_tooltip(tooltip.clone());
        shown.tooltip = tooltip;
    }
    if key != shown.icon && shown.tray.set_icon(icon(key)).is_ok() {
        shown.icon = key;
    }
}

/// A menu item was picked (`open` and `quit` are handled on the tray's thread).
fn pick(s: &mut State, id: &str) {
    if let Some(name) = id.strip_prefix("preset:") {
        if !s.busy {
            s.start(system::Action::Preset(name.to_owned()));
        }
    } else if id == "start" && s.can_start() {
        s.start(system::Action::StartService);
    } else if id == "login" {
        s.notice = system::set_autostart(!system::autostart()).err().map(Err);
    }
    sync(s);
}

/// One line on what the pad is doing: the menu's first item.
fn status(s: &State) -> String {
    match s.status() {
        Status::Checking => "Checking…".into(),
        Status::Unplugged => "Pad not connected".into(),
        Status::Starting => "Starting…".into(),
        Status::Stopped => "Service stopped".into(),
        Status::Running(None) => "No temperature reading".into(),
        // Rounded as the window's readout and the icon's tint are.
        Status::Running(Some(t)) => format!("{}°C · fan {} rpm", t.round(), fan_rpm(s).unwrap_or_default()),
    }
}

fn tooltip(s: &State) -> String {
    format!("Cooling Pad: {}", status(s))
}

fn menu(s: &State) -> Vec<TrayItem> {
    let mut items = vec![TrayItem::action("status", status(s)).enabled(false)];
    // The window's footer shows errors too, but it's usually closed while the tray is used.
    if let Some(Err(e)) = &s.notice {
        items.push(TrayItem::action("error", e.as_str()).enabled(false));
    }
    items.push(TrayItem::Separator);
    // What the daemon runs, not the window's unapplied draft.
    let active = s.presets.iter().position(|p| p.config == s.saved);
    for (i, preset) in s.presets.iter().enumerate() {
        items.push(TrayItem::check(format!("preset:{}", preset.name), title_case(&preset.name), active == Some(i)));
    }
    if active.is_none() {
        items.push(TrayItem::check("custom", "Custom", true).enabled(false));
    }
    items.push(TrayItem::Separator);
    if s.can_start() {
        items.push(TrayItem::action("start", "Start service"));
    }
    items.extend([
        TrayItem::check("login", "Start at login", system::autostart()),
        TrayItem::Separator,
        TrayItem::action("open", "Open Cooling Pad"),
        TrayItem::action("quit", "Quit"),
    ]);
    items
}

/// Tinted while the daemon drives the pad, grey otherwise.
fn icon_key(s: &State) -> Option<i32> {
    match s.status() {
        Status::Running(Some(t)) => Some(t.round() as i32),
        _ => None,
    }
}

/// The app icon's curve stroked over a faint fill, in the heat colour for `key` °C or grey.
/// Panels are mostly dark, so it uses the dark-theme ramp.
fn icon(key: Option<i32>) -> TrayIcon {
    let colour = key.map_or(rune::oklch(0.72, 0.0, 0.0), |t| heat(t as f32, true));
    let rgb = [colour.r, colour.g, colour.b].map(|c| (rune::theme::srgb_encode(c.clamp(0.0, 1.0)) * 255.0).round() as u8);
    // The curve spans x 24–104 and y 40–92: scale it to fill the icon, centred.
    let scale = (SIZE as f32 - 12.0) / 80.0;
    let at = |(x, y): (f32, f32)| (6.0 + (x - 24.0) * scale, SIZE as f32 / 2.0 + (y - 66.0) * scale);
    let points = CURVE.map(at);
    let (half_width, floor) = (3.5, at((0.0, 96.0)).1);
    let mut pixels = vec![0u8; (SIZE * SIZE * 4) as usize];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let p = (x as f32 + 0.5, y as f32 + 0.5);
            let d = points.windows(2).map(|w| segment_distance(p, w[0], w[1])).fold(f32::INFINITY, f32::min);
            let stroke = (half_width + 0.5 - d).clamp(0.0, 1.0);
            let under = curve_y(&points, p.0).is_some_and(|cy| p.1 > cy && p.1 < floor);
            let alpha = stroke.max(if under { 0.28 } else { 0.0 });
            let i = ((y * SIZE + x) * 4) as usize;
            pixels[i..i + 4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], (alpha * 255.0).round() as u8]);
        }
    }
    TrayIcon::rgba(SIZE, SIZE, pixels)
}

fn segment_distance(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

/// The curve's height at `x`, inside its span.
fn curve_y(points: &[(f32, f32)], x: f32) -> Option<f32> {
    points.windows(2).find(|w| x >= w[0].0 && x <= w[1].0).map(|w| {
        let k = (x - w[0].0) / (w[1].0 - w[0].0);
        w[0].1 + k * (w[1].1 - w[0].1)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::Service;

    /// The checked items' labels, leaving out Start at login (it reads this machine's state).
    fn checked(items: &[TrayItem]) -> Vec<&str> {
        let mut labels = Vec::new();
        for item in items {
            if let TrayItem::Check { label, checked: true, .. } = item
                && label != "Start at login"
            {
                labels.push(label.as_str());
            }
        }
        labels
    }

    fn offers_start(items: &[TrayItem]) -> bool {
        items.iter().any(|i| matches!(i, TrayItem::Action { id, .. } if id == "start"))
    }

    #[test]
    fn the_menu_checks_what_the_daemon_runs_and_offers_start_only_when_it_would_work() {
        let mut s = crate::init();
        s.presets = crate::test_presets();
        let config = |name: &str| s.presets.iter().find(|p| p.name == name).unwrap().config.clone();
        // The window has Balanced up, unapplied; the daemon runs Silent.
        (s.saved, s.draft) = (config("silent"), config("balanced"));
        (s.service, s.pad) = (Some(Service::Stopped), true);
        assert_eq!(checked(&menu(&s)), ["Silent"]);
        assert!(offers_start(&menu(&s)));

        s.busy = true;
        assert!(!offers_start(&menu(&s)));
        (s.busy, s.pad) = (false, false);
        assert!(!offers_start(&menu(&s)));

        s.saved.curve[0].percent += 5.0;
        assert_eq!(checked(&menu(&s)), ["Custom"]);
    }
}
