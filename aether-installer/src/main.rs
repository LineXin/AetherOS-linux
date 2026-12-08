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

const PAGES: [&str; 9] = [
    "welcome", "region", "keyboard", "desktop", "disk",
    "about", "network", "install", "finish",
];

const STEP_TITLES: [&str; 9] = [
    "Welcome",
    "Language & time",
    "Keyboard",
    "Desktop",
    "Disk setup",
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
        if matches!(name.as_str(), "posix" | "right" | "localtime" | "posixrules" | "leapseconds" | "tzdata.zi" | "zone.tab" | "zone1970.tab" | "iso3166.tab" | "Factory") {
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
            .filter(|d| d.get("type").and_then(|v| v.as_str()) == Some("disk"))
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
    desktop_xfce: CheckButton,
    desktop_gnome: CheckButton,
    desktop_i3: CheckButton,
    disk: ComboBoxText,
    clean: CheckButton,
    dual: CheckButton,
    manual: CheckButton,
    root_partition: Entry,
    efi_partition: Entry,
    disk_status: Label,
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
    let cancel = Button::with_label("Go back");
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
    if selections.desktop_gnome.is_active() {
        "GNOME".into()
    } else if selections.desktop_i3.is_active() {
        "i3".into()
    } else {
        "XFCE".into()
    }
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
        if root.is_empty() || efi.is_empty() {
            return Err("Enter the existing root and EFI partitions.".into());
        }
        Ok(("dual", vec![root.clone(), efi], format!("FORMAT {root}")))
    } else if selections.manual.is_active() {
        let root = selections.root_partition.text().to_string();
        let efi = selections.efi_partition.text().to_string();
        if root.is_empty() || efi.is_empty() {
            return Err("Enter the existing root and EFI partitions.".into());
        }
        Ok(("manual", vec![root.clone(), efi], format!("FORMAT {root}")))
    } else {
        Err("Choose an installation mode.".into())
    }
}

fn rounded_rectangle(
    context: &gtk::cairo::Context,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    radius: f64,
) {
    let radius = radius.min(width / 2.0).min(height / 2.0);
    context.new_sub_path();
    context.arc(x + width - radius, y + radius, radius, -std::f64::consts::FRAC_PI_2, 0.0);
    context.arc(x + width - radius, y + height - radius, radius, 0.0, std::f64::consts::FRAC_PI_2);
    context.arc(x + radius, y + height - radius, radius, std::f64::consts::FRAC_PI_2, std::f64::consts::PI);
    context.arc(x + radius, y + radius, radius, std::f64::consts::PI, 3.0 * std::f64::consts::FRAC_PI_2);
    context.close_path();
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

    let root = GtkBox::new(Orientation::Vertical, 0);
    root.add_css_class("installer-root");

    // Persistent AetherOS title bar.
    let header = GtkBox::new(Orientation::Horizontal, 14);
    header.set_margin_top(18);
    header.set_margin_bottom(16);
    header.set_margin_start(26);
    header.set_margin_end(26);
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

    let version = Label::new(Some("VERSION 0.2.0"));
    version.add_css_class("version-pill");
    header.append(&version);
    root.append(&header);

    // Left step rail and main page surface.
    let body = GtkBox::new(Orientation::Horizontal, 18);
    body.set_margin_start(24);
    body.set_margin_end(24);
    body.set_margin_bottom(14);
    body.set_vexpand(true);

    let sidebar = GtkBox::new(Orientation::Vertical, 12);
    sidebar.set_width_request(238);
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

    let content = GtkBox::new(Orientation::Vertical, 10);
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
    let page_counter = Label::new(Some("STEP 01 OF 09"));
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
    combo(&region, "Clock format", &["24-hour", "12-hour"]);
    stack.add_named(&region, Some(PAGES[1]));

    // 03 — Keyboard layouts from the XKB rules installed in the live system.
    let keyboard_page = page_box("Keyboard layout", "Select a keyboard layout available in the system XKB database.");
    let keyboard_items = available_keyboard_layouts();
    let keyboard_default = current_keyboard(&keyboard_items);
    let keyboard = combo_from_items(&keyboard_page, "Layout", &keyboard_items, keyboard_default);
    stack.add_named(&keyboard_page, Some(PAGES[2]));

    // 04 — Desktop selection cards.
    let desktop_page = page_box("Choose your desktop", "Choose the desktop environment for your AetherOS installation.");
    let desktop_choices = GtkBox::new(Orientation::Vertical, 10);
    let desktop_xfce = CheckButton::with_label("XFCE     Lightweight and familiar");
    desktop_xfce.set_active(true);
    desktop_xfce.add_css_class("choice-card");
    let desktop_gnome = CheckButton::with_label("GNOME     Modern and streamlined");
    desktop_gnome.set_group(Some(&desktop_xfce));
    desktop_gnome.add_css_class("choice-card");
    let desktop_i3 = CheckButton::with_label("i3     Keyboard-driven tiling");
    desktop_i3.set_group(Some(&desktop_xfce));
    desktop_i3.add_css_class("choice-card");
    desktop_choices.append(&desktop_xfce);
    desktop_choices.append(&desktop_gnome);
    desktop_choices.append(&desktop_i3);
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
    let manual = CheckButton::with_label("Manual — specify the existing root and EFI partitions");
    manual.set_group(Some(&clean));
    manual.add_css_class("choice-card");
    disk_page.append(&clean);
    disk_page.append(&dual);
    disk_page.append(&manual);

    let root_partition = text_entry(&disk_page, "Linux root partition (Dual Boot / Manual)", "Example: /dev/sda3");
    let efi_partition = text_entry(&disk_page, "Existing EFI System Partition", "Example: /dev/sda1");
    let disk_status = paragraph("");
    disk_status.add_css_class("status-message");
    disk_page.append(&disk_status);
    let disk_note = paragraph("The EFI partition is reused and is never formatted in Dual Boot or Manual mode. The selected Linux root partition will be formatted.");
    disk_note.add_css_class("muted-note");
    disk_page.append(&disk_note);
    stack.add_named(&disk_page, Some(PAGES[4]));

    // 06 — About.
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
    stack.add_named(&about, Some(PAGES[5]));

    // 07 — Network check. The check itself runs off the GTK main thread.
    let network = page_box(
        "Internet connection",
        "An internet connection downloads a fresh Debian base. Without internet, the installer can copy the selected desktop from this live ISO when the required components are available.",
    );
    let network_card = GtkBox::new(Orientation::Vertical, 12);
    network_card.add_css_class("surface-card");
    let network_status = paragraph("Connection has not been checked yet.");
    network_status.add_css_class("status-message");
    let check_network = Button::with_label("Check connection");
    check_network.add_css_class("secondary-action");
    network_card.append(&network_status);
    network_card.append(&check_network);
    network.append(&network_card);
    let network_status_for_click = network_status.clone();
    let network_button_for_click = check_network.clone();
    check_network.connect_clicked(move |_| {
        network_button_for_click.set_sensitive(false);
        network_status_for_click.set_text("Checking the connection…");
        let (tx, rx) = mpsc::channel::<bool>();
        thread::spawn(move || {
            let online = Command::new("curl")
                .args(["-fsSI", "--max-time", "5", "https://deb.debian.org/debian/"])
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            let _ = tx.send(online);
        });
        let status_label = network_status_for_click.clone();
        let button = network_button_for_click.clone();
        gtk::glib::timeout_add_local(Duration::from_millis(100), move || {
            match rx.try_recv() {
                Ok(true) => {
                    status_label.set_text("Internet connection detected.");
                    button.set_sensitive(true);
                    gtk::glib::ControlFlow::Break
                }
                Ok(false) => {
                    status_label.set_text("No internet connection detected. You can continue, but the installer cannot download the base system.");
                    button.set_sensitive(true);
                    gtk::glib::ControlFlow::Break
                }
                Err(mpsc::TryRecvError::Empty) => gtk::glib::ControlFlow::Continue,
                Err(mpsc::TryRecvError::Disconnected) => {
                    status_label.set_text("The connection check could not be completed.");
                    button.set_sensitive(true);
                    gtk::glib::ControlFlow::Break
                }
            }
        });
    });
    stack.add_named(&network, Some(PAGES[6]));

    // 08 — Review, then live installation progress.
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

    let progress_view = GtkBox::new(Orientation::Vertical, 18);
    progress_view.set_margin_top(18);
    progress_view.set_margin_bottom(24);
    progress_view.set_margin_start(8);
    progress_view.set_margin_end(8);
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

    let wave_area = DrawingArea::new();
    wave_area.set_content_width(680);
    wave_area.set_content_height(36);
    wave_area.set_hexpand(true);
    wave_area.set_tooltip_text(Some("Indeterminate installation activity"));
    wave_area.add_css_class("wave-progress");

    let phase = Rc::new(Cell::new(0.0_f64));
    let progress_value = Rc::new(Cell::new(None::<f64>));
    let phase_for_draw = phase.clone();
    let progress_for_draw = progress_value.clone();
    wave_area.set_draw_func(move |_, context, width, height| {
        let width = width.max(1) as f64;
        let height = height.max(1) as f64;
        let track_y = 5.0;
        let track_height = (height - 10.0).max(12.0);
        let radius = track_height / 2.0;

        rounded_rectangle(context, 1.0, track_y, width - 2.0, track_height, radius);
        context.set_source_rgba(0.30, 0.34, 0.38, 0.62);
        let _ = context.fill();

        let _ = context.save();
        rounded_rectangle(context, 1.0, track_y, width - 2.0, track_height, radius);
        context.clip();

        let phase = phase_for_draw.get();
        if let Some(value) = progress_for_draw.get() {
            let filled = (width * value.clamp(0.0, 1.0)).max(0.0);
            if filled > 1.0 {
                context.new_path();
                context.move_to(0.0, height);
                context.line_to(0.0, track_y + track_height * 0.28);
                let samples = 72;
                for sample in 0..=samples {
                    let t = sample as f64 / samples as f64;
                    let x = filled * t;
                    let y = track_y + track_height * 0.46
                        + (t * std::f64::consts::TAU * 2.2 + phase * 2.0).sin() * track_height * 0.15;
                    context.line_to(x, y);
                }
                context.line_to(filled, height);
                context.close_path();
                context.set_source_rgba(0.91, 0.40, 0.27, 1.0);
                let _ = context.fill();
            }
        } else {
            let segment_width = (width * 0.30).clamp(92.0, 220.0);
            let travel = width + segment_width;
            let x = (phase * travel * 1.45).rem_euclid(travel) - segment_width;
            let radius = 9.0_f64.min(segment_width / 5.0);
            let center = track_y + track_height * 0.5;

            context.new_path();
            context.move_to(x + radius, center);
            let top_steps = 52;
            for step in 0..=top_steps {
                let t = step as f64 / top_steps as f64;
                let px = x + radius + (segment_width - radius * 2.0) * t;
                let py = center - track_height * 0.17
                    + (t * std::f64::consts::TAU * 1.65 + phase * 5.0).sin() * track_height * 0.20;
                context.line_to(px, py);
            }
            context.curve_to(
                x + segment_width,
                center - track_height * 0.06,
                x + segment_width,
                center + track_height * 0.30,
                x + segment_width - radius,
                center + track_height * 0.23,
            );
            for step in (0..=top_steps).rev() {
                let t = step as f64 / top_steps as f64;
                let px = x + radius + (segment_width - radius * 2.0) * t;
                let py = center + track_height * 0.22
                    + (t * std::f64::consts::TAU * 1.65 + phase * 5.0 + 1.1).sin() * track_height * 0.11;
                context.line_to(px, py);
            }
            context.curve_to(
                x,
                center + track_height * 0.30,
                x,
                center - track_height * 0.06,
                x + radius,
                center,
            );
            context.close_path();
            context.set_source_rgba(0.91, 0.40, 0.27, 1.0);
            let _ = context.fill();
        }
        let _ = context.restore();
    });
    progress_view.append(&wave_area);

    let progress_operation = Label::new(Some("Waiting for authorization"));
    progress_operation.set_xalign(0.0);
    progress_operation.add_css_class("progress-operation");
    progress_view.append(&progress_operation);

    let progress_error = paragraph("");
    progress_error.add_css_class("error-message");
    progress_view.append(&progress_error);
    install_views.add_named(&progress_view, Some("running"));

    install_page.append(&install_views);
    stack.add_named(&install_page, Some(PAGES[7]));

    // 09 — Completion.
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
    finish_card.append(&paragraph("Your AetherOS system has been configured and the UEFI bootloader has been installed."));
    finish.append(&finish_card);
    stack.add_named(&finish, Some(PAGES[8]));

    let scroller = ScrolledWindow::new();
    scroller.set_policy(PolicyType::Never, PolicyType::Automatic);
    scroller.set_child(Some(&stack));
    scroller.set_hexpand(true);
    scroller.set_vexpand(false);
    scroller.set_propagate_natural_height(true);
    scroller.set_min_content_height(120);
    scroller.set_max_content_height(540);
    scroller.add_css_class("page-scroller");
    content.append(&scroller);

    body.append(&sidebar);
    body.append(&content);
    root.append(&body);

    // Bottom navigation stays in one place across every page.
    let footer = GtkBox::new(Orientation::Horizontal, 12);
    footer.set_margin_top(12);
    footer.set_margin_bottom(18);
    footer.set_margin_start(26);
    footer.set_margin_end(26);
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

    let selections = Rc::new(Selections {
        language,
        timezone,
        keyboard,
        desktop_xfce,
        desktop_gnome,
        desktop_i3,
        disk,
        clean,
        dual,
        manual,
        root_partition,
        efi_partition,
        disk_status,
        username,
        hostname,
        password,
        password_confirm,
    });

    let current = Rc::new(Cell::new(0usize));
    let animation_running = Rc::new(Cell::new(false));
    stack.set_visible_child_name(PAGES[0]);

    // Follow GTK's frame clock instead of running a fixed-rate timer. The
    // DrawingArea only queues a redraw; Cairo work stays small and on the UI thread.
    if animations_enabled {
        let running = animation_running.clone();
        let phase = phase.clone();
        let last_frame = Rc::new(Cell::new(0_i64));
        wave_area.add_tick_callback(move |widget, frame_clock| {
            if !running.get() {
                last_frame.set(0);
                return gtk::glib::ControlFlow::Continue;
            }
            let now = frame_clock.frame_time();
            let previous = last_frame.replace(now);
            if previous > 0 {
                let elapsed = (now - previous).max(0) as f64 / 1_000_000.0;
                phase.set((phase.get() + elapsed * 0.72).rem_euclid(1.0));
            }
            widget.queue_draw();
            gtk::glib::ControlFlow::Continue
        });
    }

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
        counter_back.set_text(&format!("STEP {:02} OF 09", index + 1));
        back_back.set_sensitive(index > 0);
        next_back.set_label(if index == 7 { "Install" } else { "Continue" });
    });

    let app_close = app.clone();
    close.connect_clicked(move |_| app_close.quit());

    let stack_next = stack.clone();
    let current_next = current.clone();
    let back_next = back.clone();
    let next_next = next.clone();
    let selections_next = selections.clone();
    let status_next = install_status.clone();
    let app_next = app.clone();
    let progress_stack_next = install_views.clone();
    let progress_operation_next = progress_operation.clone();
    let progress_description_next = progress_description.clone();
    let progress_error_next = progress_error.clone();
    let animation_running_next = animation_running.clone();
    let nav_next = step_rows.clone();
    let counter_next = page_counter.clone();
    let animations_enabled_next = animations_enabled;

    next.connect_clicked(move |_| {
        let index = current_next.get();
        if index == 8 {
            app_next.quit();
            return;
        }

        if index != 7 {
            if index == 4 {
                match resolve_target(&selections_next) {
                    Ok((_, _, confirmation_prefix)) => {
                        if selections_next.confirmation.text().to_string() != confirmation_prefix {
                            selections_next.disk_status.set_text(&format!(
                                "Confirmation mismatch. Type exactly: {confirmation_prefix}"
                            ));
                            return;
                        }
                        selections_next.disk_status.set_text("");
                    }
                    Err(error) => {
                        selections_next.disk_status.set_text(&error);
                        return;
                    }
                }
            }
            let new_index = index + 1;
            current_next.set(new_index);
            stack_next.set_visible_child_name(PAGES[new_index]);
            update_step_navigation(&nav_next, new_index);
            counter_next.set_text(&format!("STEP {:02} OF 09", new_index + 1));
            back_next.set_sensitive(true);
            next_next.set_label(if new_index == 7 { "Install" } else { "Continue" });
            return;
        }

        let s = selections_next.clone();
        let (mode, mut args, confirmation_prefix) = match resolve_target(&s) {
            Ok(target) => target,
            Err(error) => {
                status_next.set_text(&error);
                return;
            }
        };

        let confirmation_value = s.confirmation.text().to_string();
        if confirmation_value != confirmation_prefix {
            s.disk_status.set_text(&format!("Confirmation mismatch. Type exactly: {confirmation_prefix}"));
            current_next.set(4);
            stack_next.set_visible_child_name(PAGES[4]);
            update_step_navigation(&nav_next, 4);
            counter_next.set_text("STEP 05 OF 09");
            back_next.set_sensitive(true);
            next_next.set_label("Continue");
            return;
        }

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

        let locale = match selected(&s.language).as_str() {
            "Русский" => "ru_RU.UTF-8",
            "Қазақша" => "kk_KZ.UTF-8",
            _ => "en_US.UTF-8",
        };
        let keymap = match selected(&s.keyboard).as_str() {
            "Русский" => "ru",
            "Қазақша" => "kz",
            _ => "us",
        };
        let timezone = selected(&s.timezone);
        let desktop = selected_desktop(&s);
        args.extend([
            username_value,
            hostname_value,
            timezone,
            desktop,
            locale.to_string(),
            keymap.to_string(),
            confirmation_value,
        ]);

        status_next.set_text("Installation has started. Keep your computer powered on.");
        progress_error_next.set_text("");
        progress_description_next.set_text("The installer is working through real system operations. The wave is indeterminate because the backend does not report byte-level or percentage progress.");
        animate_label(&progress_operation_next, "Requesting administrator authorization", animations_enabled_next);
        progress_stack_next.set_visible_child_name("running");
        animation_running_next.set(true);
        next_next.set_sensitive(false);
        next_next.set_label("Installing…");
        back_next.set_sensitive(false);

        let (tx, rx) = mpsc::channel::<InstallEvent>();
        let password_for_thread = password_value.clone();
        thread::spawn(move || {
            let mut command = Command::new("pkexec");
            command.arg("/usr/local/bin/aether-install-engine").arg(mode);
            command.args(&args);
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

            if let Some(mut stdin) = child.stdin.take() {
                if let Err(error) = stdin.write_all(password_for_thread.as_bytes())
                    .and_then(|_| stdin.write_all(b"\n"))
                {
                    drop(stdin);
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = tx.send(InstallEvent::Finished(Err(format!(
                        "Could not pass the account password to the installer: {error}"
                    ))));
                    return;
                }
            }

            let stdout = child.stdout.take();
            let stderr = child.stderr.take();

            let output_reader = stdout.map(|stdout| {
                let tx = tx.clone();
                thread::spawn(move || {
                    for line in BufReader::new(stdout).lines() {
                        let Ok(line) = line else { break; };
                        if let Some(stage) = line.strip_prefix("AETHER_PROGRESS:") {
                            let _ = tx.send(InstallEvent::Stage(stage.trim().to_string()));
                        }
                    }
                })
            });

            let error_reader = stderr.map(|stderr| {
                thread::spawn(move || {
                    let mut output = String::new();
                    let _ = BufReader::new(stderr).read_to_string(&mut output);
                    output
                })
            });

            let status = child.wait();
            if let Some(reader) = output_reader {
                let _ = reader.join();
            }
            let error_output = error_reader
                .and_then(|reader| reader.join().ok())
                .unwrap_or_default();

            let result = match status {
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
            };
            let _ = tx.send(InstallEvent::Finished(result));
        });

        let animation_done = animation_running_next.clone();
        let operation_done = progress_operation_next.clone();
        let description_done = progress_description_next.clone();
        let error_done = progress_error_next.clone();
        let current_done = current_next.clone();
        let stack_done = stack_next.clone();
        let status_done = status_next.clone();
        let next_done = next_next.clone();
        let back_done = back_next.clone();
        let nav_done = nav_next.clone();
        let counter_done = counter_next.clone();

        gtk::glib::timeout_add_local(Duration::from_millis(100), move || {
            loop {
                match rx.try_recv() {
                    Ok(InstallEvent::Stage(stage)) => {
                        animate_label(&operation_done, &stage, animations_enabled_next);
                        description_done.set_text("This status comes directly from the installation engine. Completion is reported only after the operation succeeds.");
                    }
                    Ok(InstallEvent::Finished(Ok(()))) => {
                        animation_done.set(false);
                        animate_label(&operation_done, "Installation finished", animations_enabled_next);
                        description_done.set_text("AetherOS has been installed and the UEFI bootloader is ready.");
                        error_done.set_text("");
                        current_done.set(8);
                        stack_done.set_visible_child_name(PAGES[8]);
                        update_step_navigation(&nav_done, 8);
                        counter_done.set_text("STEP 09 OF 09");
                        status_done.set_text("Installation completed successfully.");
                        next_done.set_sensitive(true);
                        next_done.set_label("Finish");
                        back_done.set_sensitive(false);
                        return gtk::glib::ControlFlow::Break;
                    }
                    Ok(InstallEvent::Finished(Err(error))) => {
                        animation_done.set(false);
                        animate_label(&operation_done, "Installation stopped", animations_enabled_next);
                        description_done.set_text("The backend reported an error. Review the details below before retrying.");
                        error_done.set_text(&error);
                        status_done.set_text("Installation failed. No success state has been reported.");
                        next_done.set_sensitive(true);
                        next_done.set_label("Retry");
                        back_done.set_sensitive(true);
                        return gtk::glib::ControlFlow::Break;
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        animation_done.set(false);
                        operation_done.set_text("Installer process ended unexpectedly");
                        description_done.set_text("The GTK installer lost its connection to the backend.");
                        error_done.set_text("No completion response was received from aether-install-engine.");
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
