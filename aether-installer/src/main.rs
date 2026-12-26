use gtk::prelude::*;
use gtk::{
    Application, ApplicationWindow, Box as GtkBox, Button, CheckButton, ComboBoxText,
    Entry, Label, Orientation, PasswordEntry, PolicyType, ProgressBar, ScrolledWindow,
    Stack, StackTransitionType, TextView, Window,
};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

extern "C" {
    fn kill(pid: i32, signal: i32) -> i32;
}

const PAGES: [&str; 10] = [
    "welcome", "region", "keyboard", "desktop", "disk", "bootloader",
    "about", "network", "install", "finish",
];

const STEP_TITLES: [&str; 10] = [
    "Welcome",
    "Language & time",
    "Keyboard",
    "Desktop",
    "Disk setup",
    "Bootloader",
    "About AetherOS",
    "Network",
    "Review & install",
    "Complete",
];

enum InstallEvent {
    Stage(String),
    Log(String),
    Finished(Result<(), String>),
}

enum InstallControl {
    Cancel,
}

fn signal_process_group(process_id: u32, signal: i32) {
    unsafe {
        // The pkexec process is started in its own process group. Its engine
        // and child commands inherit that group, so cancellation reaches all.
        let _ = kill(-(process_id as i32), signal);
    }
}

fn apply_styles() {
    let provider = gtk::CssProvider::new();
    provider.load_from_data(include_str!("../style.css"));
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

fn heading(text: &str) -> Label {
    let label = Label::new(Some(text));
    label.add_css_class("page-heading");
    label.set_xalign(0.0);
    label
}

fn paragraph(text: &str) -> Label {
    let label = Label::new(Some(text));
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.add_css_class("page-copy");
    label
}

fn page_box(title: &str, description: &str) -> GtkBox {
    let page = GtkBox::new(Orientation::Vertical, 12);
    page.set_margin_top(20);
    page.set_margin_bottom(22);
    page.set_margin_start(26);
    page.set_margin_end(26);
    page.add_css_class("wizard-page");

    let title_label = heading(title);
    page.append(&title_label);
    page.append(&paragraph(description));
    page
}

fn field_label(text: &str) -> Label {
    let label = Label::new(Some(text));
    label.set_xalign(0.0);
    label.add_css_class("field-label");
    label
}

fn combo(page: &GtkBox, title: &str, values: &[&str]) -> ComboBoxText {
    page.append(&field_label(title));
    let widget = ComboBoxText::new();
    widget.add_css_class("field-input");
    widget.set_hexpand(true);
    for value in values {
        widget.append_text(value);
    }
    widget.set_active(Some(0));
    page.append(&widget);
    widget
}

fn text_entry(page: &GtkBox, title: &str, placeholder: &str) -> Entry {
    page.append(&field_label(title));
    let entry = Entry::new();
    entry.add_css_class("field-input");
    entry.set_hexpand(true);
    entry.set_placeholder_text(Some(placeholder));
    page.append(&entry);
    entry
}

const NETWORK_HELPER: &str = "/usr/local/sbin/aetheros-network-ctl";

fn run_network_helper(args: &[&str]) -> Result<String, String> {
    let output = Command::new("sudo")
        .arg("-n")
        .arg(NETWORK_HELPER)
        .args(args)
        .output()
        .map_err(|error| format!("Could not start the network helper: {error}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if output.status.success() {
        Ok(stdout)
    } else if !stderr.is_empty() {
        Err(stderr)
    } else if !stdout.is_empty() {
        Err(stdout)
    } else {
        Err(String::from(
            "NetworkManager could not complete the request. Check that Wi-Fi is enabled and try again.",
        ))
    }
}

fn run_connection_check(status: Label, button: Button) {
    button.set_sensitive(false);
    status.set_text("Checking the connection…");
    let (tx, rx) = mpsc::channel::<bool>();
    thread::spawn(move || {
        let online = Command::new("curl")
            .args(["-fsSI", "--max-time", "5", "https://deb.debian.org/debian/"])
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        let _ = tx.send(online);
    });
    gtk::glib::timeout_add_local(Duration::from_millis(100), move || {
        match rx.try_recv() {
            Ok(true) => {
                status.set_text("Internet connection detected.");
                button.set_sensitive(true);
                gtk::glib::ControlFlow::Break
            }
            Ok(false) => {
                status.set_text("No internet connection detected. You can continue, but the installer cannot download the base system.");
                button.set_sensitive(true);
                gtk::glib::ControlFlow::Break
            }
            Err(mpsc::TryRecvError::Empty) => gtk::glib::ControlFlow::Continue,
            Err(mpsc::TryRecvError::Disconnected) => {
                status.set_text("The connection check could not be completed.");
                button.set_sensitive(true);
                gtk::glib::ControlFlow::Break
            }
        }
    });
}

fn scan_wifi_networks() -> Result<Vec<(String, u32)>, String> {
    let output = run_network_helper(&["wifi-list"])?;
    let mut networks = BTreeMap::<String, u32>::new();
    for line in output.lines() {
        let Some((raw_ssid, raw_signal)) = line.rsplit_once(':') else {
            continue;
        };
        let signal = raw_signal.trim().parse::<u32>().unwrap_or(0).min(100);
        let ssid = raw_ssid.replace("\\:", ":").replace("\\\\", "\\").trim().to_string();
        if ssid.is_empty() {
            continue;
        }
        let entry = networks.entry(ssid).or_insert(0);
        if signal > *entry {
            *entry = signal;
        }
    }
    let mut list: Vec<(String, u32)> = networks.into_iter().collect();
    list.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    Ok(list)
}

fn available_locales() -> Vec<(String, String)> {
    let mut locales = BTreeMap::<String, String>::new();
    if let Ok(contents) = std::fs::read_to_string("/usr/share/i18n/SUPPORTED") {
        for line in contents.lines() {
            let mut fields = line.split_whitespace();
            let Some(locale) = fields.next() else { continue; };
            let Some(encoding) = fields.next() else { continue; };
            if !encoding.eq_ignore_ascii_case("UTF-8")
                || !locale.to_ascii_lowercase().contains("utf-8")
            {
                continue;
            }
            let label = locale
                .replace('_', " / ")
                .replace(".UTF-8", " (UTF-8)")
                .replace(".utf8", " (UTF-8)");
            locales.insert(locale.to_string(), format!("{label}"));
        }
    }
    if locales.is_empty() {
        locales.insert("C.UTF-8".into(), "C.UTF-8".into());
    }
    locales.into_iter().collect()
}

fn available_timezones() -> Vec<(String, String)> {
    let output = Command::new("timedatectl")
        .args(["list-timezones", "--no-pager"])
        .output();
    let mut zones = output
        .ok()
        .filter(|result| result.status.success())
        .map(|result| {
            String::from_utf8_lossy(&result.stdout)
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    if zones.is_empty() {
        collect_zoneinfo(Path::new("/usr/share/zoneinfo"), "", &mut zones);
    }
    zones.sort();
    zones.dedup();
    zones.into_iter().map(|zone| (zone.clone(), zone)).collect()
}

fn collect_zoneinfo(directory: &Path, prefix: &str, zones: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(directory) else { return; };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if matches!(name.as_str(), "posix" | "right" | "localtime" | "posixrules" | "leapseconds" | "leap-seconds.list" | "tzdata.zi" | "zone.tab" | "zone1970.tab" | "zonenow.tab" | "iso3166.tab" | "Factory") {
            continue;
        }
        let path = entry.path();
        let relative = if prefix.is_empty() { name.clone() } else { format!("{prefix}/{name}") };
        if path.is_dir() {
            collect_zoneinfo(&path, &relative, zones);
        } else if path.is_file() {
            zones.push(relative);
        }
    }
}

fn current_timezone(zones: &[(String, String)]) -> Option<String> {
    let timedatectl = Command::new("timedatectl")
        .args(["show", "-p", "Timezone", "--value"])
        .output()
        .ok()
        .filter(|result| result.status.success())
        .map(|result| String::from_utf8_lossy(&result.stdout).trim().to_string());
    let timezone_file = std::fs::read_to_string("/etc/timezone").ok().map(|s| s.trim().to_string());
    timedatectl
        .filter(|value| zones.iter().any(|(id, _)| id == value))
        .or_else(|| timezone_file.filter(|value| zones.iter().any(|(id, _)| id == value)))
        .or_else(|| zones.first().map(|(id, _)| id.clone()))
}

fn available_keyboard_layouts() -> Vec<(String, String)> {
    let mut layouts = BTreeMap::<String, String>::new();
    for path in ["/usr/share/X11/xkb/rules/base.lst", "/usr/share/X11/xkb/rules/evdev.lst"] {
        let Ok(contents) = std::fs::read_to_string(path) else { continue; };
        let mut in_layout_section = false;
        for line in contents.lines() {
            let line = line.trim();
            if line.starts_with("! ") {
                in_layout_section = line == "! layout";
                continue;
            }
            if !in_layout_section || line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut fields = line.split_whitespace();
            let Some(id) = fields.next() else { continue; };
            let description = fields.collect::<Vec<_>>().join(" ");
            layouts.entry(id.to_string()).or_insert_with(|| {
                if description.is_empty() { id.to_string() } else { format!("{description} ({id})") }
            });
        }
        if !layouts.is_empty() {
            break;
        }
    }
    layouts.into_iter().collect()
}

fn current_keyboard(layouts: &[(String, String)]) -> Option<String> {
    let configured = std::fs::read_to_string("/etc/default/keyboard").ok().and_then(|contents| {
        contents.lines().find_map(|line| {
            let (key, value) = line.split_once('=')?;
            if key.trim() == "XKBLAYOUT" {
                Some(value.trim().trim_matches('"').split(',').next().unwrap_or("").to_string())
            } else {
                None
            }
        })
    });
    configured
        .filter(|value| layouts.iter().any(|(id, _)| id == value))
        .or_else(|| layouts.first().map(|(id, _)| id.clone()))
}

fn combo_from_items(
    page: &GtkBox,
    title: &str,
    items: &[(String, String)],
    preferred: Option<String>,
) -> ComboBoxText {
    page.append(&field_label(title));
    let widget = ComboBoxText::new();
    widget.add_css_class("field-input");
    widget.set_hexpand(true);
    for (id, label) in items {
        widget.append(Some(id), label);
    }
    let selected_id = preferred
        .filter(|preferred| items.iter().any(|(id, _)| id == preferred))
        .or_else(|| items.first().map(|(id, _)| id.clone()));
    if let Some(id) = selected_id {
        widget.set_active_id(Some(&id));
    }
    page.append(&widget);
    widget
}

fn detected_disks() -> Vec<String> {
    let output = Command::new("lsblk")
        .args(["-J", "-o", "NAME,SIZE,TYPE,MODEL"])
        .output();
    let Ok(output) = output else { return Vec::new(); };
    if !output.status.success() { return Vec::new(); }
    let Ok(json) = serde_json::from_slice::<serde_json::Value>(&output.stdout) else {
        return Vec::new();
    };
    json.get("blockdevices")
        .and_then(|v| v.as_array())
        .map(|devices| devices.iter()
            .filter(|d| {
                d.get("type").and_then(|v| v.as_str()) == Some("disk")
                    && !d.get("name")
                        .and_then(|v| v.as_str())
                        .map(|name| name.starts_with("zram"))
                        .unwrap_or(false)
            })
            .map(|d| {
                let name = d.get("name").and_then(|v| v.as_str()).unwrap_or("unknown");
                let size = d.get("size").and_then(|v| v.as_str()).unwrap_or("unknown size");
                let model = d.get("model").and_then(|v| v.as_str()).unwrap_or("").trim();
                format!("/dev/{name} — {size} — {model}")
            })
            .collect())
        .unwrap_or_default()
}

struct Selections {
    language: ComboBoxText,
    timezone: ComboBoxText,
    keyboard: ComboBoxText,
    desktops: Vec<(&'static str, CheckButton)>,
    disk: ComboBoxText,
    clean: CheckButton,
    dual: CheckButton,
    manual: CheckButton,
    root_partition: Entry,
    efi_partition: Entry,
    disk_status: Label,
    detect_os: CheckButton,
    username: Entry,
    hostname: Entry,
    password: PasswordEntry,
    password_confirm: PasswordEntry,
}

fn selected(widget: &ComboBoxText) -> String {
    widget.active_text().map(|v| v.to_string()).unwrap_or_default()
}

fn selected_id(widget: &ComboBoxText) -> String {
    widget.active_id().map(|value| value.to_string()).unwrap_or_default()
}

fn show_acknowledgement_dialog(
    parent: &ApplicationWindow,
    title: &str,
    message: &str,
    acknowledgement: &str,
    cancel_label: &str,
    accept_label: &str,
    on_accept: impl Fn() + 'static,
) {
    let dialog = Window::builder()
        .title(title)
        .transient_for(parent)
        .modal(true)
        .default_width(490)
        .resizable(false)
        .build();

    let content = GtkBox::new(Orientation::Vertical, 14);
    content.set_margin_top(22);
    content.set_margin_bottom(20);
    content.set_margin_start(22);
    content.set_margin_end(22);
    content.add_css_class("confirmation-dialog");

    let title_label = heading(title);
    let message_label = paragraph(message);
    message_label.add_css_class("warning-body");
    let acknowledge = CheckButton::with_label(acknowledgement);
    acknowledge.add_css_class("confirmation-check");

    let actions = GtkBox::new(Orientation::Horizontal, 10);
    actions.set_halign(gtk::Align::End);
    let cancel = Button::with_label(cancel_label);
    cancel.add_css_class("secondary-action");
    let accept = Button::with_label(accept_label);
    accept.add_css_class("primary-action");
    accept.set_sensitive(false);

    let accept_for_toggle = accept.clone();
    acknowledge.connect_toggled(move |check| {
        accept_for_toggle.set_sensitive(check.is_active());
    });

    let dialog_for_cancel = dialog.clone();
    cancel.connect_clicked(move |_| dialog_for_cancel.close());

    let dialog_for_accept = dialog.clone();
    accept.connect_clicked(move |_| {
        dialog_for_accept.close();
        on_accept();
    });

    actions.append(&cancel);
    actions.append(&accept);
    content.append(&title_label);
    content.append(&message_label);
    content.append(&acknowledge);
    content.append(&actions);
    dialog.set_child(Some(&content));
    dialog.present();
}

fn selected_desktop(selections: &Selections) -> String {
    selections
        .desktops
        .iter()
        .find(|(_, button)| button.is_active())
        .map(|(id, _)| (*id).to_string())
        .unwrap_or_else(|| "XFCE".into())
}

fn resolve_target(selections: &Selections) -> Result<(&'static str, Vec<String>, String), String> {
    if selections.clean.is_active() {
        let disk_value = selected(&selections.disk);
        let disk_path = disk_value.split_whitespace().next().unwrap_or("");
        if !disk_path.starts_with("/dev/") {
            return Err("Select a target disk for the clean installation.".into());
        }
        Ok(("clean", vec![disk_path.to_string()], format!("ERASE {disk_path}")))
    } else if selections.dual.is_active() {
        let root = selections.root_partition.text().to_string();
        let efi = selections.efi_partition.text().to_string();
        if root.is_empty() {
            return Err("Enter the existing Linux root partition.".into());
        }
        // An empty EFI field selects Legacy (BIOS) mode; the engine checks that
        // a UEFI computer receives an EFI partition.
        let efi_argument = if efi.is_empty() { "-".to_string() } else { efi };
        Ok(("dual", vec![root.clone(), efi_argument], format!("FORMAT {root}")))
    } else if selections.manual.is_active() {
        let root = selections.root_partition.text().to_string();
        let efi = selections.efi_partition.text().to_string();
        if root.is_empty() {
            return Err("Enter the existing Linux root partition.".into());
        }
        let efi_argument = if efi.is_empty() { "-".to_string() } else { efi };
        Ok(("manual", vec![root.clone(), efi_argument], format!("FORMAT {root}")))
    } else {
        Err("Choose an installation mode.".into())
    }
}

fn animate_label(label: &Label, text: &str, animations_enabled: bool) {
    label.set_text(text);
    if !animations_enabled {
        label.set_opacity(1.0);
        return;
    }
    label.set_opacity(0.32);
    let label = label.clone();
    let frame = Rc::new(Cell::new(0_u8));
    let frame_step = frame.clone();
    gtk::glib::timeout_add_local(Duration::from_millis(24), move || {
        let next = frame_step.get().saturating_add(1);
        frame_step.set(next);
        let fraction = (next.min(5) as f64) / 5.0;
        label.set_opacity(0.32 + fraction * 0.68);
        if next >= 5 {
            gtk::glib::ControlFlow::Break
        } else {
            gtk::glib::ControlFlow::Continue
        }
    });
}

fn update_step_navigation(rows: &[(GtkBox, Label, Label)], current: usize) {
    for (index, (row, marker, caption)) in rows.iter().enumerate() {
        row.remove_css_class("current");
        row.remove_css_class("completed");
        row.remove_css_class("upcoming");
        marker.remove_css_class("marker-current");
        marker.remove_css_class("marker-completed");
        marker.remove_css_class("marker-upcoming");

        if index < current {
            row.add_css_class("completed");
            marker.add_css_class("marker-completed");
            marker.set_text("✓");
        } else if index == current {
            row.add_css_class("current");
            marker.add_css_class("marker-current");
            marker.set_text(&format!("{:02}", index + 1));
        } else {
            row.add_css_class("upcoming");
            marker.add_css_class("marker-upcoming");
            marker.set_text(&format!("{:02}", index + 1));
        }
        caption.set_opacity(if index <= current { 1.0 } else { 0.62 });
    }
}

fn build_ui(app: &Application) {
    apply_styles();

    let animations_enabled = gtk::Settings::default()
        .map(|settings| settings.property::<bool>("gtk-enable-animations"))
        .unwrap_or(true);

    // Small screens (for example ARM phones with a 720x1600 panel) have a narrow
    // logical width. Collapse the step rail and shrink margins so the wizard fits.
    // Reserve room for desktop panels, docks and window decorations (for
    // example the MATE panel on a 1024x768 screen), so the window opens
    // smaller than the display instead of covering or crossing it.
    let (screen_width, screen_height) = gtk::gdk::Display::default()
        .and_then(|display| display.monitors().item(0))
        .and_then(|monitor| monitor.downcast::<gtk::gdk::Monitor>().ok())
        .map(|monitor| {
            let geometry = monitor.geometry();
            (geometry.width(), geometry.height())
        })
        .unwrap_or((1080, 700));
    let compact = screen_width < 900 || screen_height < 600;
    let window_width = (screen_width - 120).clamp(360, 1040);
    let window_height = (screen_height - 170).clamp(420, 700);
    let scroller_max_height = (window_height - 200).max(180);

    let root = GtkBox::new(Orientation::Vertical, 0);
    root.add_css_class("installer-root");

    // Persistent AetherOS title bar.
    let header = GtkBox::new(Orientation::Horizontal, 14);
    header.set_margin_top(10);
    header.set_margin_bottom(10);
    header.set_margin_start(20);
    header.set_margin_end(20);
    header.add_css_class("header");

    let brand_mark = Label::new(Some("A"));
    brand_mark.add_css_class("brand-mark");
    header.append(&brand_mark);

    let brand_text = GtkBox::new(Orientation::Vertical, 1);
    let brand = Label::new(Some("AETHEROS"));
    brand.add_css_class("brand");
    brand.set_xalign(0.0);
    let brand_subtitle = Label::new(Some("SYSTEM INSTALLER"));
    brand_subtitle.add_css_class("brand-subtitle");
    brand_subtitle.set_xalign(0.0);
    brand_text.append(&brand);
    brand_text.append(&brand_subtitle);
    header.append(&brand_text);

    let header_spacer = GtkBox::new(Orientation::Horizontal, 0);
    header_spacer.set_hexpand(true);
    header.append(&header_spacer);

    let version = Label::new(Some("VERSION 0.3.0"));
    version.add_css_class("version-pill");
    header.append(&version);
    root.append(&header);

    // Left step rail and main page surface.
    let body = GtkBox::new(Orientation::Horizontal, if compact { 8 } else { 18 });
    body.set_margin_start(if compact { 8 } else { 18 });
    body.set_margin_end(if compact { 8 } else { 18 });
    body.set_margin_bottom(8);
    body.set_vexpand(true);

    let sidebar = GtkBox::new(Orientation::Vertical, 12);
    sidebar.set_width_request(if compact { 0 } else { 196 });
    sidebar.set_visible(!compact);
    sidebar.set_margin_top(4);
    sidebar.set_margin_bottom(4);
    sidebar.set_margin_start(2);
    sidebar.set_margin_end(2);
    sidebar.add_css_class("sidebar");

    let sidebar_heading = Label::new(Some("INSTALLATION"));
    sidebar_heading.set_xalign(0.0);
    sidebar_heading.add_css_class("sidebar-heading");
    sidebar.append(&sidebar_heading);

    let mut step_rows: Vec<(GtkBox, Label, Label)> = Vec::new();
    for (index, title) in STEP_TITLES.iter().enumerate() {
        let row = GtkBox::new(Orientation::Horizontal, 12);
        row.set_valign(gtk::Align::Center);
        row.add_css_class("step-row");

        let marker_text = format!("{:02}", index + 1);
        let marker = Label::new(Some(&marker_text));
        marker.add_css_class("step-marker");

        let caption = Label::new(Some(title));
        caption.add_css_class("step-caption");
        caption.set_xalign(0.0);
        caption.set_wrap(true);
        caption.set_hexpand(true);

        row.append(&marker);
        row.append(&caption);
        sidebar.append(&row);
        step_rows.push((row, marker, caption));
    }
    update_step_navigation(&step_rows, 0);

    let sidebar_spacer = GtkBox::new(Orientation::Vertical, 0);
    sidebar_spacer.set_vexpand(true);
    sidebar.append(&sidebar_spacer);
    let sidebar_note = Label::new(Some("Your system. Your space."));
    sidebar_note.set_xalign(0.0);
    sidebar_note.add_css_class("sidebar-note");
    sidebar.append(&sidebar_note);

    let content = GtkBox::new(Orientation::Vertical, 8);
    content.set_hexpand(true);
    content.set_valign(gtk::Align::Start);

    let page_meta = GtkBox::new(Orientation::Horizontal, 8);
    page_meta.set_margin_start(5);
    let page_eyebrow = Label::new(Some("AETHEROS SETUP"));
    page_eyebrow.add_css_class("page-eyebrow");
    page_eyebrow.set_xalign(0.0);
    page_meta.append(&page_eyebrow);
    let page_meta_spacer = GtkBox::new(Orientation::Horizontal, 0);
    page_meta_spacer.set_hexpand(true);
    page_meta.append(&page_meta_spacer);
    let page_counter = Label::new(Some("STEP 01 OF 10"));
    page_counter.add_css_class("page-counter");
    page_meta.append(&page_counter);
    content.append(&page_meta);

    let stack = Stack::new();
    stack.set_transition_type(StackTransitionType::SlideLeftRight);
    stack.set_transition_duration(if animations_enabled { 280 } else { 0 });
    stack.set_hexpand(true);
    stack.set_vexpand(false);
    stack.set_vhomogeneous(false);

    // 01 — Welcome.
    let welcome = page_box(
        "Welcome to AetherOS",
        "A calm, capable desktop starts here. This installer will guide you through setting up AetherOS on your computer.",
    );
    let welcome_hero = GtkBox::new(Orientation::Vertical, 12);
    welcome_hero.set_margin_top(12);
    welcome_hero.set_margin_bottom(8);
    welcome_hero.set_margin_start(2);
    welcome_hero.set_margin_end(2);
    welcome_hero.add_css_class("hero-card");

    let hero_kicker = Label::new(Some("A NEW WAY TO USE YOUR PC"));
    hero_kicker.set_xalign(0.0);
    hero_kicker.add_css_class("hero-kicker");
    let hero_title = Label::new(Some("Pure. Fast. Refined."));
    hero_title.set_xalign(0.0);
    hero_title.add_css_class("hero-title");
    let hero_copy = paragraph("AetherOS brings a focused Linux experience together with a thoughtful desktop and a distinctive visual identity.");
    welcome_hero.append(&hero_kicker);
    welcome_hero.append(&hero_title);
    welcome_hero.append(&hero_copy);
    welcome.append(&welcome_hero);
    let welcome_hint = paragraph("Before continuing, connect your power adapter and make sure important files are backed up.");
    welcome.append(&welcome_hint);
    stack.add_named(&welcome, Some(PAGES[0]));

    // 02 — Populate choices from the live system instead of maintaining a small
    // hard-coded list in the installer.
    let region = page_box("Language and time", "Choose the language and time zone that will be used by your installed system.");
    let locale_items = available_locales();
    let locale_default = std::env::var("LANG").ok();
    let language = combo_from_items(&region, "Display language (available UTF-8 locales)", &locale_items, locale_default);
    let timezone_items = available_timezones();
    let timezone_default = current_timezone(&timezone_items);
    let timezone = combo_from_items(&region, "Time zone", &timezone_items, timezone_default);
    stack.add_named(&region, Some(PAGES[1]));

    // 03 — Keyboard layouts from the XKB rules installed in the live system.
    let keyboard_page = page_box("Keyboard layout", "Select a keyboard layout available in the system XKB database.");
    let keyboard_items = available_keyboard_layouts();
    let keyboard_default = current_keyboard(&keyboard_items);
    let keyboard = combo_from_items(&keyboard_page, "Layout", &keyboard_items, keyboard_default);
    stack.add_named(&keyboard_page, Some(PAGES[2]));

    // 04 — Desktop selection cards. The id is the canonical desktop name that
    // the installation engine and the /etc/aetheros/desktops manifests use.
    const DESKTOPS: [(&str, &str, &str); 9] = [
        ("XFCE", "XFCE", "Lightweight and familiar"),
        ("GNOME", "GNOME", "Modern and streamlined"),
        ("i3", "i3", "Keyboard-driven tiling"),
        ("ICEWM", "IceWM", "Very light, fast and classic"),
        ("MATE", "MATE", "Classic and stable"),
        ("CINNAMON", "Cinnamon", "Modern and comfortable"),
        ("LXQT", "LXQt", "Lightweight Qt desktop"),
        ("OPENBOX", "Openbox", "Minimal and configurable"),
        ("FLUXBOX", "Fluxbox", "Tiny and fast"),
    ];
    let desktop_page = page_box("Choose your desktop", "Choose the desktop environment for your AetherOS installation.");
    let desktop_choices = GtkBox::new(Orientation::Vertical, 8);
    let mut desktop_buttons: Vec<(&'static str, CheckButton)> = Vec::new();
    for (index, (id, name, summary)) in DESKTOPS.iter().enumerate() {
        let button = CheckButton::with_label(&format!("{name}     {summary}"));
        if index == 0 {
            button.set_active(true);
        }
        let first = desktop_buttons.first().map(|(_, button)| button.clone());
        if let Some(first) = first.as_ref() {
            button.set_group(Some(first));
        }
        button.add_css_class("choice-card");
        desktop_choices.append(&button);
        desktop_buttons.push((*id, button));
    }
    desktop_page.append(&desktop_choices);
    stack.add_named(&desktop_page, Some(PAGES[3]));

    // 05 — Disk setup. Disk and confirmation logic intentionally stays unchanged.
    let disk_page = page_box(
        "Disk setup",
        "Choose how AetherOS should use your storage. Read each option carefully: some operations permanently erase data.",
    );
    let disk = combo(&disk_page, "Target disk for clean installation", &[]);
    let disks = detected_disks();
    for device in &disks {
        disk.append_text(device);
    }
    if !disks.is_empty() {
        disk.set_active(Some(0));
    } else {
        disk.append_text("No disks detected");
        disk.set_active(Some(0));
        disk.set_sensitive(false);
    }

    disk_page.append(&field_label("Installation mode"));
    let clean = CheckButton::with_label("Clean installation — erase the entire selected disk");
    clean.set_active(true);
    clean.add_css_class("choice-card");
    let dual = CheckButton::with_label("Dual Boot — use an existing dedicated Linux partition");
    dual.set_group(Some(&clean));
    dual.add_css_class("choice-card");
    let manual = CheckButton::with_label("Manual — specify existing root (and EFI) partitions");
    manual.set_group(Some(&clean));
    manual.add_css_class("choice-card");
    disk_page.append(&clean);
    disk_page.append(&dual);
    disk_page.append(&manual);

    let root_partition = text_entry(&disk_page, "Linux root partition (Dual Boot / Manual)", "Example: /dev/sda3");
    let efi_partition = text_entry(&disk_page, "Existing EFI System Partition (UEFI only — leave empty for Legacy BIOS)", "Example: /dev/sda1");
    let disk_status = paragraph("");
    disk_status.add_css_class("status-message");
    disk_status.set_visible(false);
    disk_page.append(&disk_status);
    let disk_note = paragraph("The EFI partition is reused and is never formatted in Dual Boot or Manual mode. The selected Linux root partition will be formatted. A Legacy (BIOS) installation needs no EFI partition: leave that field empty.");
    disk_note.add_css_class("muted-note");
    disk_page.append(&disk_note);
    stack.add_named(&disk_page, Some(PAGES[4]));

    // 06 — Bootloader. The engine detects the firmware mode and writes the
    // matching GRUB bootloader. The page shows that real mode and lets the user
    // control os-prober, which changes the GRUB configuration on the target.
    let bootloader = page_box(
        "Bootloader",
        "AetherOS installs GRUB automatically for the firmware mode this computer booted with.",
    );
    let is_uefi = Path::new("/sys/firmware/efi").exists();
    let boot_mode = if is_uefi {
        "UEFI firmware detected. The installer sets up the signed shim and GRUB with the AetherOS boot entry, and also writes the removable-media fallback loader."
    } else if cfg!(target_arch = "x86_64") {
        "Legacy (BIOS) firmware detected. The installer writes the GRUB i386-pc bootloader to the target disk."
    } else {
        "Legacy (BIOS) firmware detected. Legacy boot is available on amd64 only. Restart this computer and boot the installation media in UEFI mode."
    };
    let bootloader_card = GtkBox::new(Orientation::Vertical, 10);
    bootloader_card.add_css_class("surface-card");
    bootloader_card.append(&field_label("Detected firmware mode"));
    let boot_mode_label = paragraph(boot_mode);
    bootloader_card.append(&boot_mode_label);
    bootloader_card.append(&paragraph("Boot manager label: AetherOS"));
    bootloader.append(&bootloader_card);
    let detect_os = CheckButton::with_label("Detect other operating systems and add them to the boot menu (os-prober)");
    detect_os.set_active(true);
    detect_os.add_css_class("choice-card");
    bootloader.append(&detect_os);
    bootloader.append(&paragraph("The bootloader is installed only after you confirm the installation. On Legacy BIOS the target disk receives a 1 MiB BIOS boot partition. On UEFI the EFI System Partition is created or reused as shown in Disk setup."));
    stack.add_named(&bootloader, Some(PAGES[5]));

    // 07 — About.
    let about = page_box(
        "About AetherOS",
        "AetherOS is an independent Debian-based Linux distribution focused on a clean, fast and refined desktop experience.",
    );
    let about_card = GtkBox::new(Orientation::Vertical, 10);
    about_card.add_css_class("surface-card");
    about_card.append(&heading("Built with intent"));
    about_card.append(&paragraph("LineXin — Founder and lead developer of AetherOS."));
    about_card.append(&paragraph("Kilib1k — Developer and collaborator; proposed the idea of creating a native AetherOS installer."));
    about.append(&about_card);
    stack.add_named(&about, Some(PAGES[6]));

    // 08 — Network check and connection setup. All network commands run off
    // the GTK main thread through the restricted helper.
    let network = page_box(
        "Internet connection",
        "Connect to Wi-Fi or Ethernet to download a fresh Debian base. Without internet, the installer can copy the selected desktop from this live ISO when the required components are available.",
    );
    let network_card = GtkBox::new(Orientation::Vertical, 12);
    network_card.add_css_class("surface-card");
    let network_status = paragraph("Connection has not been checked yet.");
    network_status.add_css_class("status-message");
    network_card.append(&network_status);

    let wifi_row = GtkBox::new(Orientation::Horizontal, 8);
    let wifi_combo = ComboBoxText::new();
    wifi_combo.add_css_class("field-input");
    wifi_combo.set_hexpand(true);
    let scan_wifi = Button::with_label("Scan Wi-Fi");
    scan_wifi.add_css_class("secondary-action");
    wifi_row.append(&wifi_combo);
    wifi_row.append(&scan_wifi);
    network_card.append(&field_label("Wi-Fi networks"));
    network_card.append(&wifi_row);

    let wifi_ssid = Entry::new();
    wifi_ssid.add_css_class("field-input");
    wifi_ssid.set_hexpand(true);
    wifi_ssid.set_placeholder_text(Some("Type a network name for a hidden Wi-Fi"));
    network_card.append(&field_label("Wi-Fi network name (optional)"));
    network_card.append(&wifi_ssid);

    let wifi_password = PasswordEntry::new();
    wifi_password.add_css_class("field-input");
    wifi_password.set_placeholder_text(Some("Wi-Fi password"));
    network_card.append(&field_label("Wi-Fi password"));
    network_card.append(&wifi_password);

    let wifi_buttons = GtkBox::new(Orientation::Horizontal, 8);
    let wifi_connect = Button::with_label("Connect to Wi-Fi");
    wifi_connect.add_css_class("primary-action");
    let check_network = Button::with_label("Check connection");
    check_network.add_css_class("secondary-action");
    wifi_buttons.append(&wifi_connect);
    wifi_buttons.append(&check_network);
    network_card.append(&wifi_buttons);

    let ethernet_connect = Button::with_label("Connect by Ethernet (DHCP)");
    ethernet_connect.add_css_class("secondary-action");
    ethernet_connect.set_halign(gtk::Align::Start);
    network_card.append(&ethernet_connect);
    network.append(&network_card);

    let scan_combo = wifi_combo.clone();
    let scan_button = scan_wifi.clone();
    let scan_status = network_status.clone();
    scan_wifi.connect_clicked(move |_| {
        scan_button.set_sensitive(false);
        scan_status.set_text("Scanning for Wi-Fi networks…");
        let (tx, rx) = mpsc::channel::<Result<Vec<(String, u32)>, String>>();
        thread::spawn(move || {
            let _ = tx.send(scan_wifi_networks());
        });
        let combo = scan_combo.clone();
        let status = scan_status.clone();
        let button = scan_button.clone();
        gtk::glib::timeout_add_local(Duration::from_millis(150), move || {
            match rx.try_recv() {
                Ok(Ok(networks)) => {
                    combo.remove_all();
                    if networks.is_empty() {
                        status.set_text("No Wi-Fi networks were found. Check that Wi-Fi is enabled and that the adapter is supported.");
                    } else {
                        for (ssid, signal) in &networks {
                            combo.append(Some(ssid.as_str()), &format!("{ssid}  ({signal}%)"));
                        }
                        combo.set_active(Some(0));
                        status.set_text("Choose a Wi-Fi network, enter its password and select Connect to Wi-Fi.");
                    }
                    button.set_sensitive(true);
                    gtk::glib::ControlFlow::Break
                }
                Ok(Err(error)) => {
                    status.set_text(&error);
                    button.set_sensitive(true);
                    gtk::glib::ControlFlow::Break
                }
                Err(mpsc::TryRecvError::Empty) => gtk::glib::ControlFlow::Continue,
                Err(mpsc::TryRecvError::Disconnected) => {
                    status.set_text("The Wi-Fi scan could not be completed.");
                    button.set_sensitive(true);
                    gtk::glib::ControlFlow::Break
                }
            }
        });
    });

    let connect_combo = wifi_combo.clone();
    let connect_ssid = wifi_ssid.clone();
    let connect_password = wifi_password.clone();
    let connect_button = wifi_connect.clone();
    let connect_status = network_status.clone();
    let connect_check_button = check_network.clone();
    wifi_connect.connect_clicked(move |_| {
        let typed = connect_ssid.text().trim().to_string();
        let ssid = if typed.is_empty() {
            connect_combo
                .active_id()
                .map(|id| id.to_string())
                .unwrap_or_default()
        } else {
            typed
        };
        if ssid.is_empty() {
            connect_status.set_text("Scan for Wi-Fi networks and choose one, or type the network name.");
            return;
        }
        let password = connect_password.text().to_string();
        connect_button.set_sensitive(false);
        connect_status.set_text(&format!("Connecting to Wi-Fi network “{ssid}”…"));
        let (tx, rx) = mpsc::channel::<Result<String, String>>();
        thread::spawn(move || {
            let result = if password.is_empty() {
                run_network_helper(&["wifi-connect", ssid.as_str()])
            } else {
                run_network_helper(&["wifi-connect", ssid.as_str(), password.as_str()])
            };
            let _ = tx.send(result);
        });
        let status = connect_status.clone();
        let button = connect_button.clone();
        let check_button = connect_check_button.clone();
        gtk::glib::timeout_add_local(Duration::from_millis(150), move || {
            match rx.try_recv() {
                Ok(Ok(_)) => {
                    button.set_sensitive(true);
                    status.set_text("Connected. Checking internet access…");
                    run_connection_check(status.clone(), check_button.clone());
                    gtk::glib::ControlFlow::Break
                }
                Ok(Err(error)) => {
                    status.set_text(&error);
                    button.set_sensitive(true);
                    gtk::glib::ControlFlow::Break
                }
                Err(mpsc::TryRecvError::Empty) => gtk::glib::ControlFlow::Continue,
                Err(mpsc::TryRecvError::Disconnected) => {
                    status.set_text("The Wi-Fi connection request could not be completed.");
                    button.set_sensitive(true);
                    gtk::glib::ControlFlow::Break
                }
            }
        });
    });

    let eth_button = ethernet_connect.clone();
    let eth_status = network_status.clone();
    let eth_check_button = check_network.clone();
    ethernet_connect.connect_clicked(move |_| {
        eth_button.set_sensitive(false);
        eth_status.set_text("Connecting by Ethernet…");
        let (tx, rx) = mpsc::channel::<Result<String, String>>();
        thread::spawn(move || {
            let _ = tx.send(run_network_helper(&["ethernet-connect"]));
        });
        let status = eth_status.clone();
        let button = eth_button.clone();
        let check_button = eth_check_button.clone();
        gtk::glib::timeout_add_local(Duration::from_millis(150), move || {
            match rx.try_recv() {
                Ok(Ok(_)) => {
                    button.set_sensitive(true);
                    status.set_text("Ethernet connected. Checking internet access…");
                    run_connection_check(status.clone(), check_button.clone());
                    gtk::glib::ControlFlow::Break
                }
                Ok(Err(error)) => {
                    status.set_text(&error);
                    button.set_sensitive(true);
                    gtk::glib::ControlFlow::Break
                }
                Err(mpsc::TryRecvError::Empty) => gtk::glib::ControlFlow::Continue,
                Err(mpsc::TryRecvError::Disconnected) => {
                    status.set_text("The Ethernet connection request could not be completed.");
                    button.set_sensitive(true);
                    gtk::glib::ControlFlow::Break
                }
            }
        });
    });

    let check_status = network_status.clone();
    let check_button = check_network.clone();
    check_network.connect_clicked(move |_| {
        run_connection_check(check_status.clone(), check_button.clone());
    });
    stack.add_named(&network, Some(PAGES[7]));

    // 09 — Review, then live installation progress.
    let install_page = page_box(
        "Review and install",
        "Confirm your account details before starting. Disk preparation and installation only begin after you select Install.",
    );
    let install_views = Stack::new();
    install_views.set_transition_type(StackTransitionType::Crossfade);
    install_views.set_transition_duration(if animations_enabled { 240 } else { 0 });
    install_views.set_hexpand(true);
    install_views.set_vexpand(false);
    install_views.set_vhomogeneous(false);

    let review_view = GtkBox::new(Orientation::Vertical, 14);
    review_view.add_css_class("review-view");
    let account_card = GtkBox::new(Orientation::Vertical, 10);
    account_card.add_css_class("surface-card");
    let account_title = Label::new(Some("Your account"));
    account_title.set_xalign(0.0);
    account_title.add_css_class("section-title");
    account_card.append(&account_title);

    let username = text_entry(&account_card, "Username", "aether");
    let hostname = text_entry(&account_card, "Computer name", "aetheros");
    let password = PasswordEntry::new();
    password.add_css_class("field-input");
    password.set_placeholder_text(Some("Create a password"));
    account_card.append(&field_label("Account password"));
    account_card.append(&password);
    let password_confirm = PasswordEntry::new();
    password_confirm.add_css_class("field-input");
    password_confirm.set_placeholder_text(Some("Repeat the password"));
    account_card.append(&field_label("Confirm password"));
    account_card.append(&password_confirm);
    review_view.append(&account_card);

    let install_status = paragraph("Ready when you are. No disk changes have been made.");
    install_status.add_css_class("status-message");
    review_view.append(&install_status);
    install_views.add_named(&review_view, Some("review"));

    let progress_view = GtkBox::new(Orientation::Vertical, 12);
    progress_view.set_margin_top(12);
    progress_view.set_margin_bottom(14);
    progress_view.set_margin_start(4);
    progress_view.set_margin_end(4);
    progress_view.add_css_class("progress-view");

    let progress_badge = Label::new(Some("INSTALLATION IN PROGRESS"));
    progress_badge.set_halign(gtk::Align::Start);
    progress_badge.add_css_class("progress-badge");
    progress_view.append(&progress_badge);

    let progress_title = Label::new(Some("Bringing AetherOS to life"));
    progress_title.set_xalign(0.0);
    progress_title.add_css_class("progress-title");
    progress_view.append(&progress_title);

    let progress_description = paragraph("The installer is preparing your system. Keep your computer powered on.");
    progress_view.append(&progress_description);

    let progress_bar = ProgressBar::new();
    progress_bar.set_hexpand(true);
    progress_bar.set_show_text(false);
    progress_bar.set_pulse_step(0.055);
    progress_bar.add_css_class("install-progress");
    progress_view.append(&progress_bar);

    let show_logs = Button::with_label("Show logs");
    show_logs.set_halign(gtk::Align::Start);
    show_logs.add_css_class("logs-toggle");
    let logs_view = TextView::new();
    logs_view.set_editable(false);
    logs_view.set_cursor_visible(false);
    logs_view.set_monospace(true);
    logs_view.set_wrap_mode(gtk::WrapMode::WordChar);
    logs_view.add_css_class("installer-logs");
    let logs_buffer = logs_view.buffer();
    logs_buffer.set_text("Installer output will appear here.");
    let logs_scroll = ScrolledWindow::new();
    logs_scroll.set_policy(PolicyType::Automatic, PolicyType::Automatic);
    logs_scroll.set_child(Some(&logs_view));
    logs_scroll.set_min_content_height(100);
    logs_scroll.set_max_content_height(190);
    logs_scroll.set_propagate_natural_height(true);
    logs_scroll.set_visible(false);
    logs_scroll.add_css_class("logs-panel");
    let progress_operation = Label::new(Some("Waiting for authorization"));
    progress_operation.set_xalign(0.0);
    progress_operation.add_css_class("progress-operation");
    progress_view.append(&progress_operation);

    let progress_error = paragraph("");
    progress_error.add_css_class("error-message");
    progress_error.set_visible(false);

    show_logs.set_visible(false);
    logs_scroll.set_visible(false);
    progress_view.append(&show_logs);
    progress_view.append(&logs_scroll);
    progress_view.append(&progress_error);
    install_views.add_named(&progress_view, Some("running"));

    install_page.append(&install_views);
    stack.add_named(&install_page, Some(PAGES[8]));

    // 10 — Completion.
    let finish = page_box(
        "AetherOS is ready",
        "The installation completed successfully. Remove the USB installation media and restart your computer to enter your new system.",
    );
    let finish_card = GtkBox::new(Orientation::Vertical, 12);
    finish_card.add_css_class("success-card");
    let success_mark = Label::new(Some("✓"));
    success_mark.add_css_class("success-mark");
    success_mark.set_halign(gtk::Align::Start);
    let success_title = Label::new(Some("Installation complete"));
    success_title.add_css_class("success-title");
    success_title.set_xalign(0.0);
    finish_card.append(&success_mark);
    finish_card.append(&success_title);
    finish_card.append(&paragraph("Your AetherOS system has been configured and the bootloader has been installed."));
    finish.append(&finish_card);
    let finish_status = paragraph("");
    finish_status.add_css_class("status-message");
    finish.append(&finish_status);
    let restart_row = GtkBox::new(Orientation::Horizontal, 10);
    let restart = Button::with_label("Restart computer");
    restart.add_css_class("primary-action");
    let restart_status = finish_status.clone();
    restart.connect_clicked(move |_| {
        restart_status.set_text("Restarting the computer… Remove the installation media.");
        match Command::new("systemctl").arg("reboot").status() {
            Ok(status) if status.success() => {}
            Ok(_) => restart_status.set_text("The system did not accept the restart request. Remove the installation media and restart the computer manually."),
            Err(error) => restart_status.set_text(&format!("Could not restart automatically ({error}). Remove the installation media and restart the computer manually.")),
        }
    });
    restart_row.append(&restart);
    finish.append(&restart_row);
    stack.add_named(&finish, Some(PAGES[9]));

    let scroller = ScrolledWindow::new();
    scroller.set_policy(PolicyType::Never, PolicyType::Automatic);
    scroller.set_child(Some(&stack));
    scroller.set_hexpand(true);
    scroller.set_vexpand(false);
    scroller.set_propagate_natural_height(true);
    scroller.set_min_content_height(120);
    scroller.set_max_content_height(scroller_max_height);
    scroller.add_css_class("page-scroller");
    content.append(&scroller);

    body.append(&sidebar);
    body.append(&content);
    root.append(&body);

    // Bottom navigation stays in one place across every page.
    let footer = GtkBox::new(Orientation::Horizontal, 12);
    footer.set_margin_top(8);
    footer.set_margin_bottom(10);
    footer.set_margin_start(if compact { 10 } else { 20 });
    footer.set_margin_end(if compact { 10 } else { 20 });
    footer.add_css_class("footer");

    let footer_hint = Label::new(Some("AETHEROS  •  NATIVE INSTALLER"));
    footer_hint.add_css_class("footer-note");
    footer.append(&footer_hint);
    let footer_spacer = GtkBox::new(Orientation::Horizontal, 0);
    footer_spacer.set_hexpand(true);
    footer.append(&footer_spacer);

    let back = Button::with_label("Back");
    back.add_css_class("secondary-action");
    let close = Button::with_label("Close");
    close.add_css_class("text-action");
    let next = Button::with_label("Continue");
    next.add_css_class("primary-action");
    footer.append(&back);
    footer.append(&close);
    footer.append(&next);
    root.append(&footer);

    let window = ApplicationWindow::builder()
        .application(app)
        .title("AetherOS Installer")
        .default_width(window_width)
        .default_height(window_height)
        .resizable(true)
        .child(&root)
        .build();
    window.set_size_request(if compact { 320 } else { 760 }, if compact { 420 } else { 520 });

    let logs_scroll_toggle = logs_scroll.clone();
    let logs_toggle_button = show_logs.clone();
    show_logs.connect_clicked(move |_| {
        let visible = !logs_scroll_toggle.is_visible();
        logs_scroll_toggle.set_visible(visible);
        logs_toggle_button.set_label(if visible { "Hide logs" } else { "Show logs" });
    });

    let selections = Rc::new(Selections {
        language,
        timezone,
        keyboard,
        desktops: desktop_buttons,
        disk,
        clean,
        dual,
        manual,
        root_partition,
        efi_partition,
        disk_status,
        detect_os,
        username,
        hostname,
        password,
        password_confirm,
    });

    let current = Rc::new(Cell::new(0usize));
    let animation_running = Rc::new(Cell::new(false));
    stack.set_visible_child_name(PAGES[0]);

    // GTK's native ProgressBar provides an indeterminate pulse because the
    // engine reports operation boundaries, not byte-level installation progress.


    let installation_active = Rc::new(Cell::new(false));
    let cancellation_pending = Rc::new(Cell::new(false));
    let install_acknowledged = Rc::new(Cell::new(false));
    let control_sender = Rc::new(RefCell::new(None::<mpsc::Sender<InstallControl>>));

    let window_for_cancel = window.clone();
    let active_for_cancel = installation_active.clone();
    let pending_for_cancel = cancellation_pending.clone();
    let sender_for_cancel = control_sender.clone();
    let close_for_cancel = close.clone();
    let next_for_cancel = next.clone();
    let status_for_cancel = install_status.clone();
    let operation_for_cancel = progress_operation.clone();
    let cancel_action: Rc<dyn Fn()> = Rc::new(move || {
        if !active_for_cancel.get() || pending_for_cancel.get() {
            return;
        }
        let sender = sender_for_cancel.clone();
        let pending = pending_for_cancel.clone();
        let close_button = close_for_cancel.clone();
        let next_button = next_for_cancel.clone();
        let status = status_for_cancel.clone();
        let operation = operation_for_cancel.clone();
        show_acknowledgement_dialog(
            &window_for_cancel,
            "Stop installation?",
            "Stopping now can leave the target system only partially installed. The installer will request a safe stop and attempt to unmount temporary filesystems, but data already formatted or overwritten cannot be restored.",
            "I understand that the target may be left partially installed.",
            "Keep installing",
            "Stop installation",
            move || {
                let sent = sender
                    .borrow()
                    .as_ref()
                    .map(|sender| sender.send(InstallControl::Cancel).is_ok())
                    .unwrap_or(false);
                if sent {
                    pending.set(true);
                    status.set_text("Cancellation requested. Waiting for the installer to stop safely…");
                    operation.set_text("Stopping installation safely…");
                    close_button.set_label("Stopping…");
                    close_button.set_sensitive(false);
                    next_button.set_sensitive(false);
                }
            },
        );
    });

    let app_close = app.clone();
    let active_for_close = installation_active.clone();
    let cancel_for_close = cancel_action.clone();
    close.connect_clicked(move |_| {
        if active_for_close.get() {
            cancel_for_close();
        } else {
            app_close.quit();
        }
    });

    let active_for_window = installation_active.clone();
    let cancel_for_window = cancel_action.clone();
    window.connect_close_request(move |_| {
        if active_for_window.get() {
            cancel_for_window();
            gtk::glib::Propagation::Stop
        } else {
            gtk::glib::Propagation::Proceed
        }
    });

    let stack_back = stack.clone();
    let current_back = current.clone();
    let next_back = next.clone();
    let back_back = back.clone();
    let nav_back = step_rows.clone();
    let counter_back = page_counter.clone();
    back.connect_clicked(move |_| {
        let index = current_back.get().saturating_sub(1);
        current_back.set(index);
        stack_back.set_visible_child_name(PAGES[index]);
        update_step_navigation(&nav_back, index);
        counter_back.set_text(&format!("STEP {:02} OF 10", index + 1));
        back_back.set_sensitive(index > 0);
        next_back.set_label(if index == 8 { "Retry" } else { "Continue" });
    });

    let stack_next = stack.clone();
    let current_next = current.clone();
    let back_next = back.clone();
    let next_next = next.clone();
    let selections_next = selections.clone();
    let status_next = install_status.clone();
    let app_next = app.clone();
    let parent_next = window.clone();
    let progress_stack_next = install_views.clone();
    let progress_operation_next = progress_operation.clone();
    let progress_description_next = progress_description.clone();
    let progress_error_next = progress_error.clone();
    let progress_bar_next = progress_bar.clone();
    let progress_logs_next = logs_buffer.clone();
    let show_logs_next = show_logs.clone();
    let logs_scroll_next = logs_scroll.clone();
    let animation_running_next = animation_running.clone();
    let installation_active_next = installation_active.clone();
    let control_sender_next = control_sender.clone();
    let install_acknowledged_next = install_acknowledged.clone();
    let nav_next = step_rows.clone();
    let counter_next = page_counter.clone();
    let animations_enabled_next = animations_enabled;

    next.connect_clicked(move |_| {
        let index = current_next.get();
        if index == 9 {
            app_next.quit();
            return;
        }

        // Page 8 is the review page that starts the installation. Every other
        // page only advances the wizard.
        if index != 8 {
            if index == 4 {
                match resolve_target(&selections_next) {
                    Ok(_) => {
                        selections_next.disk_status.set_text("");
                        selections_next.disk_status.set_visible(false);
                    },
                    Err(error) => {
                        selections_next.disk_status.set_text(&error);
                        selections_next.disk_status.set_visible(true);
                        return;
                    }
                }
            }
            let new_index = index + 1;
            current_next.set(new_index);
            stack_next.set_visible_child_name(PAGES[new_index]);
            update_step_navigation(&nav_next, new_index);
            counter_next.set_text(&format!("STEP {:02} OF 10", new_index + 1));
            back_next.set_sensitive(true);
            next_next.set_label(if new_index == 8 { "Install" } else { "Continue" });
            return;
        }

        let s = selections_next.clone();
        let (mode, mut args, confirmation_value) = match resolve_target(&s) {
            Ok(target) => target,
            Err(error) => {
                status_next.set_text(&error);
                return;
            }
        };

        let username_value = s.username.text().to_string();
        let hostname_value = s.hostname.text().to_string();
        let password_value = s.password.text().to_string();
        let password_confirm_value = s.password_confirm.text().to_string();
        if username_value.is_empty() || hostname_value.is_empty() || password_value.is_empty() {
            status_next.set_text("Enter a username, computer name and password.");
            return;
        }
        if password_value != password_confirm_value {
            status_next.set_text("Passwords do not match. Please retype them.");
            return;
        }

        let locale = selected_id(&s.language);
        let keymap = selected_id(&s.keyboard);
        let timezone = selected_id(&s.timezone);
        if locale.is_empty() || keymap.is_empty() || timezone.is_empty() {
            status_next.set_text("A system language, time zone and keyboard layout must be selected. Check the live system locale and XKB data.");
            return;
        }
        let desktop = selected_desktop(&s);

        // A final explicit double-check replaces typing a device path. The
        // engine still receives its validated confirmation token, but the
        // token is only generated after this acknowledgement.
        if !install_acknowledged_next.get() {
            let operation = if mode == "clean" {
                format!(
                    "Clean installation will erase the partition table and all data on {}.",
                    args.first().map(String::as_str).unwrap_or("the selected disk")
                )
            } else {
                let efi = args.get(1).map(String::as_str).unwrap_or("");
                let boot = if efi.is_empty() || efi == "-" {
                    String::from("The bootloader will be written to the disk that holds this partition.")
                } else {
                    format!("The EFI partition {efi} will be reused without formatting.")
                };
                format!(
                    "The Linux root partition {} will be formatted. {boot}",
                    args.first().map(String::as_str).unwrap_or("the selected root partition")
                )
            };
            let message = format!(
                "{operation}\n\nAetherOS is provided without warranties. You are responsible for choosing the correct disk and keeping backups. The AetherOS developers are not liable for data loss, damage to your existing system, or loss of access to this computer."
            );
            let acknowledged = install_acknowledged_next.clone();
            let install_button = next_next.clone();
            show_acknowledgement_dialog(
                &parent_next,
                "One last check",
                &message,
                "I understand the risks and have backed up important data.",
                "Go back",
                "Continue to installation",
                move || {
                    acknowledged.set(true);
                    install_button.emit_clicked();
                },
            );
            return;
        }
        install_acknowledged_next.set(false);

        let detect_os_value = if s.detect_os.is_active() { "detect-os=yes" } else { "detect-os=no" };
        args.extend([
            username_value,
            hostname_value,
            timezone,
            desktop,
            locale,
            keymap,
            confirmation_value,
            detect_os_value.to_string(),
        ]);

        status_next.set_text("Installation has started. Keep your computer powered on.");
        progress_error_next.set_text("");
        progress_error_next.set_visible(false);
        progress_logs_next.set_text("");
        progress_description_next.set_text("The progress bar is indeterminate: installation operations do not expose reliable percentage completion.");
        animate_label(&progress_operation_next, "Requesting administrator authorization", animations_enabled_next);
        progress_stack_next.set_visible_child_name("running");
        show_logs_next.set_visible(true);
        show_logs_next.set_label("Show logs");
        logs_scroll_next.set_visible(false);
        installation_active_next.set(true);
        animation_running_next.set(true);
        next_next.set_sensitive(false);
        next_next.set_label("Installing…");
        back_next.set_sensitive(false);

        let close_button = close.clone();
        close_button.set_sensitive(true);
        close_button.set_label("Cancel");

        let bar = progress_bar_next.clone();
        let pulse_active = animation_running_next.clone();
        if animations_enabled_next {
            bar.set_show_text(false);
            gtk::glib::timeout_add_local(Duration::from_millis(45), move || {
                if pulse_active.get() {
                    bar.pulse();
                    gtk::glib::ControlFlow::Continue
                } else {
                    bar.set_fraction(0.0);
                    gtk::glib::ControlFlow::Break
                }
            });
        } else {
            // Reduced-motion mode keeps the bar static and labels the ongoing
            // operation instead of repeatedly animating the indicator.
            bar.set_show_text(true);
            bar.set_text(Some("Working…"));
        }

        let (tx, rx) = mpsc::channel::<InstallEvent>();
        let (control_tx, control_rx) = mpsc::channel::<InstallControl>();
        *control_sender_next.borrow_mut() = Some(control_tx);

        let password_for_thread = password_value.clone();
        thread::spawn(move || {
            let mut command = Command::new("pkexec");
            command.arg("/usr/local/bin/aether-install-engine").arg(mode);
            command.args(&args);
            command.process_group(0);
            command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());

            let mut child = match command.spawn() {
                Ok(child) => child,
                Err(error) => {
                    let _ = tx.send(InstallEvent::Finished(Err(format!(
                        "Could not start privileged installer: {error}"
                    ))));
                    return;
                }
            };
            let process_id = child.id();

            if let Some(mut stdin) = child.stdin.take() {
                if let Err(error) = stdin.write_all(password_for_thread.as_bytes())
                    .and_then(|_| stdin.write_all(b"\n"))
                {
                    drop(stdin);
                    signal_process_group(process_id, 15);
                    let _ = child.wait();
                    let _ = tx.send(InstallEvent::Finished(Err(format!(
                        "Could not pass the account password to the installer: {error}"
                    ))));
                    return;
                }
            }

            let stdout_reader = child.stdout.take().map(|stdout| {
                let tx = tx.clone();
                thread::spawn(move || {
                    for line in BufReader::new(stdout).lines() {
                        let Ok(line) = line else { break; };
                        if let Some(stage) = line.strip_prefix("AETHER_PROGRESS:") {
                            let _ = tx.send(InstallEvent::Stage(stage.trim().to_string()));
                        } else {
                            let _ = tx.send(InstallEvent::Log(line));
                        }
                    }
                })
            });

            let stderr_reader = child.stderr.take().map(|stderr| {
                let tx = tx.clone();
                thread::spawn(move || {
                    let mut output = String::new();
                    for line in BufReader::new(stderr).lines() {
                        let Ok(line) = line else { break; };
                        output.push_str(&line);
                        output.push('\n');
                        let _ = tx.send(InstallEvent::Log(line));
                    }
                    output
                })
            });

            let mut cancel_started: Option<Instant> = None;
            let mut force_killed = false;
            let status = loop {
                if cancel_started.is_none() {
                    if let Ok(InstallControl::Cancel) = control_rx.try_recv() {
                        cancel_started = Some(Instant::now());
                        signal_process_group(process_id, 15);
                        let _ = tx.send(InstallEvent::Stage("Stopping installation safely".into()));
                    }
                }

                if !force_killed
                    && cancel_started
                        .map(|started| started.elapsed() >= Duration::from_secs(30))
                        .unwrap_or(false)
                {
                    signal_process_group(process_id, 9);
                    force_killed = true;
                }

                match child.try_wait() {
                    Ok(Some(status)) => break Ok(status),
                    Ok(None) => {}
                    Err(error) => break Err(error),
                }
                thread::sleep(Duration::from_millis(100));
            };

            if let Some(reader) = stdout_reader {
                let _ = reader.join();
            }
            let error_output = stderr_reader
                .and_then(|reader| reader.join().ok())
                .unwrap_or_default();

            let result = if cancel_started.is_some() {
                Err(format!(
                    "Installation was cancelled. The target may be partially installed. The engine was asked to unmount temporary filesystems before exiting.\n{error_output}"
                ))
            } else {
                match status {
                    Ok(status) if status.success() => Ok(()),
                    Ok(_) => {
                        let message = error_output.trim();
                        Err(if message.is_empty() {
                            "Installer exited with an error.".into()
                        } else {
                            message.to_string()
                        })
                    }
                    Err(error) => Err(format!("Could not wait for the installer process: {error}")),
                }
            };
            let _ = tx.send(InstallEvent::Finished(result));
        });

        let animation_done = animation_running_next.clone();
        let active_done = installation_active_next.clone();
        let pending_done = cancellation_pending.clone();
        let sender_done = control_sender_next.clone();
        let operation_done = progress_operation_next.clone();
        let description_done = progress_description_next.clone();
        let error_done = progress_error_next.clone();
        let current_done = current_next.clone();
        let stack_done = stack_next.clone();
        let status_done = status_next.clone();
        let next_done = next_next.clone();
        let back_done = back_next.clone();
        let close_done = close.clone();
        let acknowledged_done = install_acknowledged_next.clone();
        let nav_done = nav_next.clone();
        let counter_done = counter_next.clone();
        let logs_done = progress_logs_next.clone();

        gtk::glib::timeout_add_local(Duration::from_millis(100), move || {
            loop {
                match rx.try_recv() {
                    Ok(InstallEvent::Stage(stage)) => {
                        animate_label(&operation_done, &stage, animations_enabled_next);
                        description_done.set_text("The current operation is reported directly by the installation engine.");
                    }
                    Ok(InstallEvent::Log(line)) => {
                        let mut end = logs_done.end_iter();
                        logs_done.insert(&mut end, &format!("{line}\n"));
                    }
                    Ok(InstallEvent::Finished(Ok(()))) => {
                        animation_done.set(false);
                        active_done.set(false);
                        pending_done.set(false);
                        *sender_done.borrow_mut() = None;
                        close_done.set_sensitive(true);
                        close_done.set_label("Close");
                        animate_label(&operation_done, "Installation finished", animations_enabled_next);
                        description_done.set_text("AetherOS has been installed and the bootloader is ready.");
                        error_done.set_text("");
                        error_done.set_visible(false);
                        current_done.set(9);
                        stack_done.set_visible_child_name(PAGES[9]);
                        update_step_navigation(&nav_done, 9);
                        counter_done.set_text("STEP 10 OF 10");
                        status_done.set_text("Installation completed successfully.");
                        next_done.set_sensitive(true);
                        next_done.set_label("Finish");
                        back_done.set_sensitive(false);
                        return gtk::glib::ControlFlow::Break;
                    }
                    Ok(InstallEvent::Finished(Err(error))) => {
                        animation_done.set(false);
                        active_done.set(false);
                        pending_done.set(false);
                        *sender_done.borrow_mut() = None;
                        close_done.set_sensitive(true);
                        close_done.set_label("Close");
                        acknowledged_done.set(false);
                        let cancelled = error.to_ascii_lowercase().contains("cancelled");
                        animate_label(
                            &operation_done,
                            if cancelled { "Installation cancelled" } else { "Installation stopped" },
                            animations_enabled_next,
                        );
                        description_done.set_text(
                            if cancelled {
                                "The installer stopped. The target may be partially installed; inspect the logs before retrying."
                            } else {
                                "The backend reported an error. Review the details below before retrying."
                            }
                        );
                        error_done.set_text(&error);
                        error_done.set_visible(true);
                        status_done.set_text(if cancelled {
                            "Installation cancelled. No automatic rollback was performed."
                        } else {
                            "Installation failed. Review the logs and correct the problem before retrying."
                        });
                        next_done.set_sensitive(true);
                        next_done.set_label("Retry");
                        back_done.set_sensitive(true);
                        return gtk::glib::ControlFlow::Break;
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        animation_done.set(false);
                        active_done.set(false);
                        pending_done.set(false);
                        *sender_done.borrow_mut() = None;
                        close_done.set_sensitive(true);
                        close_done.set_label("Close");
                        acknowledged_done.set(false);
                        operation_done.set_text("Installer process ended unexpectedly");
                        description_done.set_text("The GTK installer lost its connection to the backend.");
                        error_done.set_text("No completion response was received from aether-install-engine.");
                        error_done.set_visible(true);
                        status_done.set_text("Installer process ended unexpectedly. Check the logs.");
                        next_done.set_sensitive(true);
                        next_done.set_label("Retry");
                        back_done.set_sensitive(true);
                        return gtk::glib::ControlFlow::Break;
                    }
                }
            }
            gtk::glib::ControlFlow::Continue
        });

        s.password.set_text("");
        s.password_confirm.set_text("");
    });

    back.set_sensitive(false);

    window.present();
}

fn main() {
    let app = Application::builder()
        .application_id("org.aetheros.installer")
        .build();
    app.connect_activate(build_ui);
    app.run();
}
