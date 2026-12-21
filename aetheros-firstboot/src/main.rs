use gtk4::gdk::Display;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4::{
    Application, ApplicationWindow, Box as GtkBox, Button, CheckButton, ComboBoxText,
    CssProvider, Entry, Label, Orientation, PasswordEntry, PolicyType, ScrolledWindow, Stack,
    StackTransitionType, STYLE_PROVIDER_PRIORITY_APPLICATION,
};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

const APP_ID: &str = "org.aetheros.FirstBoot";
const HELPER: &str = "/usr/local/sbin/aetheros-firstboot-ctl";
const DONE_MARKER: &str = "/var/lib/aetheros/firstboot-done";
const PAGES: [&str; 9] = [
    "welcome", "language", "region", "timezone", "keyboard", "account", "internet", "desktop",
    "finish",
];
const STEP_TITLES: [&str; 9] = [
    "Welcome",
    "Language",
    "Region",
    "Time zone",
    "Keyboard",
    "Account",
    "Internet",
    "Desktop",
    "Finish",
];

enum FbMessage {
    Step(String),
    WifiDone(Result<(), String>),
    CheckDone(bool),
    Finished(Result<String, String>),
}

fn run_capture(program: &str, args: &[&str]) -> (bool, String) {
    match Command::new(program).args(args).output() {
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            let msg = if !stdout.is_empty() { stdout } else { stderr };
            (out.status.success(), msg)
        }
        Err(error) => (false, error.to_string()),
    }
}

fn run_helper(args: &[&str], stdin_data: Option<&str>) -> Result<String, String> {
    let mut command = Command::new("sudo");
    command.arg("-n").arg(HELPER).args(args);
    command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn().map_err(|e| format!("Could not start the setup helper: {e}"))?;
    if let Some(data) = stdin_data {
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(data.as_bytes()).map_err(|e| e.to_string())?;
            stdin.write_all(b"\n").map_err(|e| e.to_string())?;
        }
    } else {
        drop(child.stdin.take());
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if out.status.success() {
        Ok(if stdout.is_empty() { stderr } else { stdout })
    } else {
        Err(if stderr.is_empty() { stdout } else { stderr })
    }
}

fn label(text: &str, class: &str) -> Label {
    let l = Label::new(Some(text));
    l.set_xalign(0.0);
    if !class.is_empty() {
        l.add_css_class(class);
    }
    l
}

fn wrap_label(text: &str, class: &str) -> Label {
    let l = label(text, class);
    l.set_wrap(true);
    l
}

fn field_label(text: &str) -> Label {
    label(text, "field-label")
}

fn page_box(title: &str, description: &str) -> GtkBox {
    let page = GtkBox::new(Orientation::Vertical, 12);
    page.set_margin_top(18);
    page.set_margin_bottom(20);
    page.set_margin_start(24);
    page.set_margin_end(24);
    page.add_css_class("wizard-page");
    page.append(&label(title, "page-heading"));
    page.append(&wrap_label(description, "page-copy"));
    page
}

fn available_locales() -> Vec<(String, String)> {
    let mut locales = BTreeMap::<String, String>::new();
    if let Ok(contents) = fs::read_to_string("/usr/share/i18n/SUPPORTED") {
        for line in contents.lines() {
            let mut fields = line.split_whitespace();
            let Some(locale) = fields.next() else { continue; };
            let Some(encoding) = fields.next() else { continue; };
            if !encoding.eq_ignore_ascii_case("UTF-8") || !locale.to_ascii_lowercase().contains("utf-8") {
                continue;
            }
            let pretty = locale.replace('_', " / ").replace(".UTF-8", " (UTF-8)").replace(".utf8", " (UTF-8)");
            locales.insert(locale.to_string(), pretty);
        }
    }
    if locales.is_empty() {
        locales.insert("C.UTF-8".into(), "C.UTF-8".into());
    }
    locales.into_iter().collect()
}

fn current_locale() -> Option<String> {
    for key in ["LANG", "LC_ALL", "LC_MESSAGES"] {
        if let Ok(value) = std::env::var(key) {
            let value = value.trim().to_string();
            if !value.is_empty() {
                return Some(value);
            }
        }
    }
    fs::read_to_string("/etc/default/locale").ok().and_then(|contents| {
        contents.lines().find_map(|line| {
            let (key, value) = line.split_once('=')?;
            if key.trim() == "LANG" {
                Some(value.trim().trim_matches('"').to_string())
            } else {
                None
            }
        })
    })
}

fn available_keyboards() -> Vec<(String, String)> {
    let mut layouts = BTreeMap::<String, String>::new();
    for path in ["/usr/share/X11/xkb/rules/base.lst", "/usr/share/X11/xkb/rules/evdev.lst"] {
        let Ok(contents) = fs::read_to_string(path) else { continue; };
        let mut in_layout = false;
        for line in contents.lines() {
            let line = line.trim();
            if line.starts_with("! ") {
                in_layout = line == "! layout";
                continue;
            }
            if !in_layout || line.is_empty() || line.starts_with('#') {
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

fn current_keyboard() -> Option<String> {
    fs::read_to_string("/etc/default/keyboard").ok().and_then(|contents| {
        contents.lines().find_map(|line| {
            let (key, value) = line.split_once('=')?;
            if key.trim() == "XKBLAYOUT" {
                Some(value.trim().trim_matches('"').split(',').next().unwrap_or("").to_string())
            } else {
                None
            }
        })
    })
}

struct RegionData {
    regions: Vec<(String, String)>,
    zones_by_region: HashMap<String, Vec<String>>,
    current_zone: Option<String>,
    current_region: Option<String>,
}

fn load_regions() -> RegionData {
    let mut region_names = BTreeMap::<String, String>::new();
    if let Ok(contents) = fs::read_to_string("/usr/share/zoneinfo/iso3166.tab") {
        for line in contents.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut fields = line.splitn(2, '\t');
            let Some(code) = fields.next() else { continue; };
            let name = fields.next().unwrap_or(code).trim().to_string();
            region_names.insert(code.to_string(), name);
        }
    }
    let mut zones_by_region: HashMap<String, Vec<String>> = HashMap::new();
    if let Ok(contents) = fs::read_to_string("/usr/share/zoneinfo/zone.tab") {
        for line in contents.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let fields: Vec<&str> = line.split('\t').collect();
            if fields.len() < 3 {
                continue;
            }
            let code = fields[0].to_string();
            let zone = fields[2].trim().to_string();
            if zone.is_empty() {
                continue;
            }
            zones_by_region.entry(code).or_default().push(zone);
        }
    }
    for zones in zones_by_region.values_mut() {
        zones.sort();
        zones.dedup();
    }
    let mut regions: Vec<(String, String)> = zones_by_region
        .keys()
        .map(|code| {
            let name = region_names.get(code).cloned().unwrap_or_else(|| code.clone());
            (code.clone(), format!("{name} ({code})"))
        })
        .collect();
    regions.sort_by(|a, b| a.1.cmp(&b.1));
    if regions.is_empty() {
        zones_by_region.insert("UTC".to_string(), vec!["Etc/UTC".to_string()]);
        regions.push(("UTC".to_string(), "UTC (UTC)".to_string()));
    }

    let mut current_zone = None;
    if let Ok(link) = fs::read_link("/etc/localtime") {
        let text = link.to_string_lossy().to_string();
        if let Some(pos) = text.find("zoneinfo/") {
            current_zone = Some(text[pos + "zoneinfo/".len()..].to_string());
        }
    }
    if current_zone.is_none() {
        current_zone = fs::read_to_string("/etc/timezone").ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    }
    if current_zone.is_none() {
        let (ok, out) = run_capture("timedatectl", &["show", "-p", "Timezone", "--value"]);
        if ok && !out.is_empty() {
            current_zone = Some(out);
        }
    }
    let current_zone = current_zone.filter(|zone| zones_by_region.values().any(|zones| zones.contains(zone)));
    let current_region = current_zone.as_ref().and_then(|zone| {
        zones_by_region
            .iter()
            .find(|(_, zones)| zones.contains(zone))
            .map(|(code, _)| code.clone())
    });

    RegionData { regions, zones_by_region, current_zone, current_region }
}

fn available_sessions() -> Vec<(String, String)> {
    let mut sessions = Vec::new();
    if let Ok(entries) = fs::read_dir("/usr/share/xsessions") {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                continue;
            }
            let Some(id) = path.file_stem().and_then(|s| s.to_str()).map(str::to_string) else { continue; };
            let mut name = id.clone();
            if let Ok(contents) = fs::read_to_string(&path) {
                for line in contents.lines() {
                    if let Some(value) = line.strip_prefix("Name=") {
                        let value = value.trim();
                        if !value.is_empty() {
                            name = value.to_string();
                        }
                        break;
                    }
                }
            }
            sessions.push((id, name));
        }
    }
    sessions.sort_by(|a, b| a.1.cmp(&b.1));
    sessions
}

fn current_session(sessions: &[(String, String)]) -> Option<String> {
    let env = std::env::var("XDG_CURRENT_DESKTOP").or_else(|_| std::env::var("DESKTOP_SESSION")).unwrap_or_default();
    let env_lower = env.to_lowercase();
    sessions
        .iter()
        .find(|(id, name)| env_lower.contains(&id.to_lowercase()) || name.to_lowercase() == env_lower)
        .map(|(id, _)| id.clone())
        .or_else(|| sessions.first().map(|(id, _)| id.clone()))
}

fn current_user() -> String {
    let user = std::env::var("USER").or_else(|_| std::env::var("LOGNAME")).unwrap_or_default();
    if user.is_empty() || user == "root" {
        let (ok, out) = run_capture("id", &["-un"]);
        if ok && out != "root" {
            return out;
        }
        String::new()
    } else {
        user
    }
}

fn apply_styles() {
    let css = CssProvider::new();
    css.load_from_data(
        "
        window, .root { background: @theme_bg_color; color: @theme_fg_color; }
        .header { background: @theme_base_color; border-bottom: 1px solid alpha(@theme_fg_color, 0.12); }
        .brand-mark { background: #e96f4b; color: #ffffff; border-radius: 12px; min-width: 38px; min-height: 38px; font-weight: 900; font-size: 20px; }
        .brand { font-size: 15px; font-weight: 850; letter-spacing: 1.8px; }
        .brand-subtitle, .footer-note, .sidebar-heading { font-size: 10px; color: alpha(@theme_fg_color, 0.6); letter-spacing: 1.3px; }
        .wizard-page { }
        .page-heading { font-size: 22px; font-weight: 800; }
        .page-copy { font-size: 13px; color: alpha(@theme_fg_color, 0.72); }
        .field-label { font-size: 12px; font-weight: 600; color: alpha(@theme_fg_color, 0.72); }
        .card { background: alpha(@theme_fg_color, 0.05); border: 1px solid alpha(@theme_fg_color, 0.12); border-radius: 12px; padding: 14px; }
        .status { font-size: 12px; color: alpha(@theme_fg_color, 0.75); }
        .log { font-family: monospace; font-size: 11px; }
        .step-row { padding: 7px 10px; border-radius: 9px; }
        .step-row.current { background: alpha(#e96f4b, 0.16); }
        .step-caption { font-size: 12px; }
        .step-marker { font-size: 11px; font-weight: 800; color: alpha(@theme_fg_color, 0.65); min-width: 22px; }
        .step-row.current .step-marker { color: #e96f4b; }
        button.primary-action { background: #e96f4b; color: #ffffff; border: none; font-weight: 700; padding: 8px 16px; border-radius: 9px; }
        button.primary-action:hover { background: #f17850; }
        button.secondary-action { padding: 8px 14px; border-radius: 9px; }
        button.text-action { padding: 8px 10px; }
        entry, comboboxtext, combobox > button { border-radius: 8px; }
        ",
    );
    if let Some(display) = Display::default() {
        gtk4::style_context_add_provider_for_display(&display, &css, STYLE_PROVIDER_PRIORITY_APPLICATION);
    }
}

fn combo(page: &GtkBox, title: &str, items: &[(String, String)], preferred: Option<String>) -> ComboBoxText {
    page.append(&field_label(title));
    let widget = ComboBoxText::new();
    widget.set_hexpand(true);
    for (id, text) in items {
        widget.append(Some(id), text);
    }
    let selected = preferred
        .filter(|preferred| items.iter().any(|(id, _)| id == preferred))
        .or_else(|| items.first().map(|(id, _)| id.clone()));
    if let Some(id) = selected {
        widget.set_active_id(Some(&id));
    }
    page.append(&widget);
    widget
}

fn active_id(widget: &ComboBoxText) -> String {
    widget.active_id().map(|v| v.to_string()).unwrap_or_default()
}

fn build_ui(app: &Application) {
    apply_styles();
    let (tx, rx) = mpsc::channel::<FbMessage>();

    let window = ApplicationWindow::builder()
        .application(app)
        .title("AetherOS First Boot Setup")
        .default_width(980)
        .default_height(700)
        .build();

    let root = GtkBox::new(Orientation::Vertical, 0);
    root.add_css_class("root");

    let header = GtkBox::new(Orientation::Horizontal, 12);
    header.add_css_class("header");
    header.set_margin_top(10);
    header.set_margin_bottom(10);
    header.set_margin_start(18);
    header.set_margin_end(18);
    let mark = Label::new(Some("A"));
    mark.add_css_class("brand-mark");
    header.append(&mark);
    let brand = GtkBox::new(Orientation::Vertical, 1);
    brand.append(&label("AETHEROS", "brand"));
    brand.append(&label("FIRST BOOT SETUP", "brand-subtitle"));
    header.append(&brand);
    let spacer = GtkBox::new(Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    header.append(&spacer);
    let counter = label("STEP 01 OF 09", "brand-subtitle");
    header.append(&counter);
    root.append(&header);

    let body = GtkBox::new(Orientation::Horizontal, 14);
    body.set_vexpand(true);
    body.set_margin_start(12);
    body.set_margin_end(12);
    body.set_margin_bottom(8);

    let sidebar = GtkBox::new(Orientation::Vertical, 4);
    sidebar.set_size_request(190, -1);
    sidebar.set_margin_top(12);
    sidebar.append(&label("SETUP STEPS", "sidebar-heading"));
    let mut step_rows: Vec<(GtkBox, Label, Label)> = Vec::new();
    for (index, title) in STEP_TITLES.iter().enumerate() {
        let row = GtkBox::new(Orientation::Horizontal, 8);
        row.add_css_class("step-row");
        let marker = label(&format!("{:02}", index + 1), "step-marker");
        let caption = label(title, "step-caption");
        caption.set_hexpand(true);
        row.append(&marker);
        row.append(&caption);
        sidebar.append(&row);
        step_rows.push((row, marker, caption));
    }
    body.append(&sidebar);

    let stack = Stack::new();
    stack.set_transition_type(StackTransitionType::SlideLeftRight);
    stack.set_transition_duration(220);
    stack.set_hexpand(true);
    stack.set_vhomogeneous(false);

    // 0 — Welcome.
    let welcome = page_box(
        "Welcome to AetherOS",
        "This wizard finishes the setup of your new AetherOS system: language and region, time zone, keyboard, your account, internet access and the desktop session.",
    );
    let welcome_card = GtkBox::new(Orientation::Vertical, 8);
    welcome_card.add_css_class("card");
    welcome_card.append(&label("Pure. Fast. Refined.", "page-heading"));
    welcome_card.append(&wrap_label("You can change every option later in the system settings. No changes are made until you select Finish setup on the last page.", "page-copy"));
    welcome.append(&welcome_card);
    stack.add_named(&welcome, Some(PAGES[0]));

    // 1 — Language.
    let language_page = page_box("Language", "Choose the display language for your account. The list comes from the UTF-8 locales installed on this system.");
    let locale_items = available_locales();
    let language = combo(&language_page, "Display language", &locale_items, current_locale());
    stack.add_named(&language_page, Some(PAGES[1]));

    // 2 — Region.
    let region_page = page_box("Region", "Choose your region. The next step lists the time zones that belong to this region.");
    let region_data = load_regions();
    let region = combo(&region_page, "Region", &region_data.regions, region_data.current_region.clone());
    stack.add_named(&region_page, Some(PAGES[2]));

    // 3 — Time zone.
    let timezone_page = page_box("Time zone", "Choose the time zone for the selected region. The system clock and applications will use it.");
    let timezone = ComboBoxText::new();
    timezone.set_hexpand(true);
    timezone_page.append(&field_label("Time zone"));
    timezone_page.append(&timezone);
    stack.add_named(&timezone_page, Some(PAGES[3]));

    // 4 — Keyboard.
    let keyboard_page = page_box("Keyboard layout", "Choose the keyboard layout from the XKB database installed on this system.");
    let keyboard_items = available_keyboards();
    let keyboard = combo(&keyboard_page, "Layout", &keyboard_items, current_keyboard());
    stack.add_named(&keyboard_page, Some(PAGES[4]));

    // 5 — Account.
    let account_page = page_box("Your account", "Create or update your user account. The account can use administrator privileges with sudo.");
    let account_card = GtkBox::new(Orientation::Vertical, 8);
    account_card.add_css_class("card");
    let detected_user = current_user();
    account_card.append(&field_label("Username"));
    let username = Entry::new();
    username.set_placeholder_text(Some("Example: alex"));
    username.set_text(&detected_user);
    account_card.append(&username);
    account_card.append(&field_label("Full name"));
    let fullname = Entry::new();
    fullname.set_placeholder_text(Some("Example: Alex Example"));
    account_card.append(&fullname);
    account_card.append(&field_label("Password"));
    let password = PasswordEntry::new();
    password.set_placeholder_text(Some("Create a password"));
    account_card.append(&password);
    account_card.append(&field_label("Confirm password"));
    let password_confirm = PasswordEntry::new();
    password_confirm.set_placeholder_text(Some("Repeat the password"));
    account_card.append(&password_confirm);
    let admin = CheckButton::with_label("Allow this account to administer the computer (sudo group)");
    admin.set_active(true);
    account_card.append(&admin);
    account_page.append(&account_card);
    let account_status = wrap_label("", "status");
    account_page.append(&account_status);
    stack.add_named(&account_page, Some(PAGES[5]));

    // 6 — Internet.
    let internet_page = page_box("Internet", "Connect to a Wi-Fi network now, or skip this step and connect later from the desktop.");
    let net_card = GtkBox::new(Orientation::Vertical, 8);
    net_card.add_css_class("card");
    let (nm_ok, devices) = run_capture("nmcli", &["-t", "-f", "DEVICE,TYPE,STATE,CONNECTION", "device"]);
    let net_text = if nm_ok && !devices.is_empty() {
        format!("NetworkManager interfaces:\n{}", devices.replace(":", "  ·  "))
    } else if nm_ok {
        "NetworkManager is available but no interfaces were listed.".to_string()
    } else {
        "NetworkManager (nmcli) is not available on this system. Connect from the desktop after setup.".to_string()
    };
    let net_status = wrap_label(&net_text, "status");
    net_card.append(&net_status);
    net_card.append(&field_label("Wi-Fi network name (SSID)"));
    let ssid = Entry::new();
    ssid.set_placeholder_text(Some("Example: Home Wi-Fi"));
    net_card.append(&ssid);
    net_card.append(&field_label("Wi-Fi password (leave empty for an open network)"));
    let wifi_password = PasswordEntry::new();
    wifi_password.set_placeholder_text(Some("Wi-Fi password"));
    net_card.append(&wifi_password);
    let net_buttons = GtkBox::new(Orientation::Horizontal, 10);
    let connect_btn = Button::with_label("Connect to Wi-Fi");
    connect_btn.add_css_class("primary-action");
    let check_btn = Button::with_label("Test internet");
    check_btn.add_css_class("secondary-action");
    net_buttons.append(&connect_btn);
    net_buttons.append(&check_btn);
    net_card.append(&net_buttons);
    internet_page.append(&net_card);
    stack.add_named(&internet_page, Some(PAGES[6]));

    // 7 — Desktop.
    let desktop_page = page_box("Desktop session", "Choose the desktop session that will start when this account logs in. The list shows the sessions installed on this computer.");
    let sessions = available_sessions();
    let desktop_card = GtkBox::new(Orientation::Vertical, 8);
    desktop_card.add_css_class("card");
    let mut session_buttons: Vec<(String, CheckButton)> = Vec::new();
    if sessions.is_empty() {
        desktop_card.append(&wrap_label("No desktop session files were found in /usr/share/xsessions. This step will be skipped.", "page-copy"));
    } else {
        let selected = current_session(&sessions);
        for (id, name) in &sessions {
            let button = CheckButton::with_label(name);
            if session_buttons.is_empty() {
                button.set_active(true);
            } else if let Some((_, first)) = session_buttons.first() {
                button.set_group(Some(first));
            }
            if selected.as_deref() == Some(id.as_str()) {
                button.set_active(true);
            }
            desktop_card.append(&button);
            session_buttons.push((id.clone(), button));
        }
    }
    desktop_page.append(&desktop_card);
    stack.add_named(&desktop_page, Some(PAGES[7]));

    // 8 — Finish.
    let finish_page = page_box("Finish setup", "Review the summary and select Finish setup. The setup helper asks for no terminal input and applies the selected options.");
    let finish_summary = wrap_label("", "page-copy");
    finish_page.append(&finish_summary);
    let finish_card = GtkBox::new(Orientation::Vertical, 8);
    finish_card.add_css_class("card");
    let finish_status = wrap_label("Ready to apply the settings.", "status");
    let finish_log = wrap_label("", "log");
    let finish_buttons = GtkBox::new(Orientation::Horizontal, 10);
    let finish_btn = Button::with_label("Finish setup");
    finish_btn.add_css_class("primary-action");
    let restart_btn = Button::with_label("Restart computer");
    restart_btn.add_css_class("secondary-action");
    restart_btn.set_sensitive(false);
    finish_buttons.append(&finish_btn);
    finish_buttons.append(&restart_btn);
    finish_card.append(&finish_status);
    finish_card.append(&finish_log);
    finish_card.append(&finish_buttons);
    finish_page.append(&finish_card);
    stack.add_named(&finish_page, Some(PAGES[8]));

    let scroller = ScrolledWindow::new();
    scroller.set_policy(PolicyType::Never, PolicyType::Automatic);
    scroller.set_child(Some(&stack));
    scroller.set_hexpand(true);
    scroller.set_vexpand(true);
    body.append(&scroller);
    root.append(&body);

    let footer = GtkBox::new(Orientation::Horizontal, 12);
    footer.set_margin_top(8);
    footer.set_margin_bottom(10);
    footer.set_margin_start(18);
    footer.set_margin_end(18);
    let footer_note = label("AETHEROS  •  FIRST BOOT SETUP", "footer-note");
    footer.append(&footer_note);
    let footer_spacer = GtkBox::new(Orientation::Horizontal, 0);
    footer_spacer.set_hexpand(true);
    footer.append(&footer_spacer);
    let back = Button::with_label("Back");
    back.add_css_class("secondary-action");
    back.set_sensitive(false);
    let next = Button::with_label("Continue");
    next.add_css_class("primary-action");
    footer.append(&back);
    footer.append(&next);
    root.append(&footer);

    // Populate the time zone list for a region and keep a sensible selection.
    fn fill_timezones(timezone: &ComboBoxText, data: &RegionData, region_code: &str, wanted: Option<&str>) {
        timezone.remove_all();
        let zones = data.zones_by_region.get(region_code).cloned().unwrap_or_default();
        for zone in &zones {
            timezone.append(Some(zone), zone);
        }
        let chosen = wanted
            .filter(|zone| zones.iter().any(|z| z == zone))
            .map(str::to_string)
            .or_else(|| zones.first().cloned());
        if let Some(zone) = chosen {
            timezone.set_active_id(Some(&zone));
        }
    }
    let initial_region = region_data.current_region.clone().or_else(|| region_data.regions.first().map(|(code, _)| code.clone())).unwrap_or_default();
    if let Some((code, _)) = region_data.regions.iter().find(|(code, _)| *code == initial_region) {
        region.set_active_id(Some(code));
    }
    fill_timezones(&timezone, &region_data, &initial_region, region_data.current_zone.as_deref());
    {
        let timezone_c = timezone.clone();
        let region_data_c = Rc::new(region_data);
        let region_data_ref = region_data_c.clone();
        region.connect_changed(move |combo| {
            let code = active_id(combo);
            fill_timezones(&timezone_c, &region_data_ref, &code, None);
        });
    }

    // Shared UI state needed by page validation and the finish worker.
    struct Ui {
        stack: Stack,
        step_rows: Vec<(GtkBox, Label, Label)>,
        counter: Label,
        back: Button,
        next: Button,
        language: ComboBoxText,
        region: ComboBoxText,
        timezone: ComboBoxText,
        keyboard: ComboBoxText,
        account_status: Label,
        username: Entry,
        fullname: Entry,
        password: PasswordEntry,
        password_confirm: PasswordEntry,
        admin: CheckButton,
        sessions: Vec<(String, CheckButton)>,
        net_status: Label,
        ssid: Entry,
        wifi_password: PasswordEntry,
        connect_btn: Button,
        check_btn: Button,
        finish_summary: Label,
        finish_status: Label,
        finish_log: Label,
        finish_btn: Button,
        restart_btn: Button,
    }
    let ui = Rc::new(Ui {
        stack: stack.clone(),
        step_rows: step_rows.clone(),
        counter: counter.clone(),
        back: back.clone(),
        next: next.clone(),
        language,
        region,
        timezone,
        keyboard,
        account_status,
        username,
        fullname,
        password,
        password_confirm,
        admin,
        sessions: session_buttons,
        net_status: net_status.clone(),
        ssid: ssid.clone(),
        wifi_password: wifi_password.clone(),
        connect_btn: connect_btn.clone(),
        check_btn: check_btn.clone(),
        finish_summary: finish_summary.clone(),
        finish_status: finish_status.clone(),
        finish_log: finish_log.clone(),
        finish_btn: finish_btn.clone(),
        restart_btn: restart_btn.clone(),
    });

    let show_page = {
        let ui = ui.clone();
        move |index: usize| {
            for (i, (row, _, _)) in ui.step_rows.iter().enumerate() {
                row.remove_css_class("current");
                if i == index {
                    row.add_css_class("current");
                }
            }
            if index == 8 {
                let desktop = ui
                    .sessions
                    .iter()
                    .find(|(_, button)| button.is_active())
                    .map(|(id, _)| id.clone())
                    .unwrap_or_default();
                let summary = format!(
                    "Language: {}\nRegion: {}\nTime zone: {}\nKeyboard: {}\nAccount: {}\nDesktop session: {}",
                    active_id(&ui.language),
                    active_id(&ui.region),
                    active_id(&ui.timezone),
                    active_id(&ui.keyboard),
                    ui.username.text(),
                    if desktop.is_empty() { "(unchanged)".to_string() } else { desktop }
                );
                ui.finish_summary.set_text(&summary);
            }
            ui.stack.set_visible_child_name(PAGES[index]);
            ui.counter.set_text(&format!("STEP {:02} OF 09", index + 1));
            ui.back.set_sensitive(index > 0);
            ui.next.set_label(if index == 8 { "Finish" } else { "Continue" });
            ui.next.set_sensitive(index != 8);
        }
    };

    {
        let ui = ui.clone();
        let show_page = show_page.clone();
        let next = next.clone();
        next.connect_clicked(move |_| {
            let name = ui.stack.visible_child_name().map(|n| n.to_string()).unwrap_or_default();
            let Some(index) = PAGES.iter().position(|p| *p == name) else { return; };
            if index >= 8 {
                return;
            }
            if index == 5 {
                // Validate the account fields before leaving the account page.
                let user = ui.username.text().to_string();
                let pass = ui.password.text().to_string();
                let confirm = ui.password_confirm.text().to_string();
                let valid_user = !user.is_empty()
                    && user.len() <= 32
                    && user.as_bytes()[0].is_ascii_lowercase()
                    && user.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-');
                if !valid_user {
                    ui.account_status.set_text("Username must start with a lowercase letter and contain only lowercase letters, digits, _ or -.");
                    return;
                }
                if pass.is_empty() || pass != confirm {
                    ui.account_status.set_text("Enter the same non-empty password in both fields.");
                    return;
                }
                ui.account_status.set_text("");
            }
            let target = index + 1;
            show_page(target);
        });
    }

    {
        let ui = ui.clone();
        back.connect_clicked(move |_| {
            let name = ui.stack.visible_child_name().map(|n| n.to_string()).unwrap_or_default();
            let Some(index) = PAGES.iter().position(|p| *p == name) else { return; };
            if index > 0 {
                for (i, (row, _, _)) in ui.step_rows.iter().enumerate() {
                    row.remove_css_class("current");
                    if i == index - 1 {
                        row.add_css_class("current");
                    }
                }
                ui.stack.set_visible_child_name(PAGES[index - 1]);
                ui.counter.set_text(&format!("STEP {:02} OF 09", index));
                ui.back.set_sensitive(index - 1 > 0);
                ui.next.set_label(if index - 1 == 8 { "Finish" } else { "Continue" });
                ui.next.set_sensitive(index - 1 != 8);
            }
        });
    }

    // Wi-Fi connect runs off the main thread through the restricted helper.
    {
        let ui = ui.clone();
        let tx = tx.clone();
        connect_btn.connect_clicked(move |_| {
            let ssid_value = ui.ssid.text().to_string();
            let pass_value = ui.wifi_password.text().to_string();
            if ssid_value.is_empty() {
                ui.net_status.set_text("Enter the Wi-Fi network name (SSID) first.");
                return;
            }
            ui.net_status.set_text(&format!("Connecting to {ssid_value}…"));
            ui.connect_btn.set_sensitive(false);
            let tx = tx.clone();
            let ssid_thread = ssid_value.clone();
            let pass_thread = pass_value.clone();
            thread::spawn(move || {
                let result = run_helper(&["wifi", &ssid_thread, &pass_thread], None);
                let _ = tx.send(FbMessage::WifiDone(result.map(|_| ())));
            });
        });
    }

    {
        let ui = ui.clone();
        let tx = tx.clone();
        check_btn.connect_clicked(move |_| {
            ui.net_status.set_text("Testing the internet connection…");
            let tx = tx.clone();
            thread::spawn(move || {
                let ok = Command::new("curl")
                    .args(["-fsSI", "--max-time", "6", "https://deb.debian.org/debian/"])
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false);
                let _ = tx.send(FbMessage::CheckDone(ok));
            });
        });
    }

    // Finish setup: apply each selected option through the helper in order.
    {
        let ui = ui.clone();
        let tx = tx.clone();
        finish_btn.connect_clicked(move |_| {
            let locale = active_id(&ui.language);
            let zone = active_id(&ui.timezone);
            let layout = active_id(&ui.keyboard);
            let user = ui.username.text().to_string();
            let full = ui.fullname.text().to_string();
            let pass = ui.password.text().to_string();
            let pass_confirm = ui.password_confirm.text().to_string();
            let admin_flag = if ui.admin.is_active() { "1".to_string() } else { "0".to_string() };
            let desktop = ui.sessions.iter().find(|(_, b)| b.is_active()).map(|(id, _)| id.clone()).unwrap_or_default();
            if locale.is_empty() || zone.is_empty() || layout.is_empty() {
                ui.finish_status.set_text("Language, time zone and keyboard must be selected. Go back and check those pages.");
                return;
            }
            if user.is_empty() {
                ui.finish_status.set_text("Enter a username on the Account page.");
                return;
            }
            if pass.is_empty() || pass != pass_confirm {
                ui.finish_status.set_text("Passwords are empty or do not match. Go back to the Account page.");
                return;
            }
            ui.finish_btn.set_sensitive(false);
            ui.next.set_sensitive(false);
            ui.back.set_sensitive(false);
            ui.finish_btn.set_label("Applying…");
            ui.finish_status.set_text("Applying the selected settings…");
            ui.finish_log.set_text("");
            let tx = tx.clone();
            thread::spawn(move || {
                let mut steps: Vec<(Vec<String>, Option<String>)> = Vec::new();
                steps.push((vec!["set-locale".into(), locale], None));
                steps.push((vec!["set-timezone".into(), zone], None));
                steps.push((vec!["set-keyboard".into(), layout], None));
                steps.push((vec!["set-user".into(), user.clone(), full.clone(), admin_flag], Some(format!("{pass}\n"))));
                if !desktop.is_empty() {
                    steps.push((vec!["set-session".into(), user.clone(), desktop], None));
                }
                steps.push((vec!["finish".into()], None));
                let mut log = String::new();
                for (args, stdin_data) in steps {
                    let _ = tx.send(FbMessage::Step(format!("Running {}…", args.join(" "))));
                    let borrowed: Vec<&str> = args.iter().map(String::as_str).collect();
                    match run_helper(&borrowed, stdin_data.as_deref()) {
                        Ok(output) => {
                            if !output.is_empty() {
                                log.push_str(&output);
                                log.push('\n');
                            }
                        }
                        Err(error) => {
                            let _ = tx.send(FbMessage::Finished(Err(format!("{error}\n{log}"))));
                            return;
                        }
                    }
                }
                let _ = tx.send(FbMessage::Finished(Ok(log)));
            });
        });
    }

    {
        let restart_status = finish_status.clone();
        restart_btn.connect_clicked(move |_| {
            restart_status.set_text("Restarting the computer…");
            match Command::new("systemctl").arg("reboot").status() {
                Ok(status) if status.success() => {}
                Ok(_) => restart_status.set_text("The system did not accept the restart request. Restart the computer manually."),
                Err(error) => restart_status.set_text(&format!("Could not restart automatically ({error}). Restart the computer manually.")),
            }
        });
    }

    // Message pump for background operations.
    {
        let ui = ui.clone();
        glib::timeout_add_local(Duration::from_millis(120), move || {
            loop {
                match rx.try_recv() {
                    Ok(FbMessage::Step(step)) => {
                        ui.finish_status.set_text(&step);
                    }
                    Ok(FbMessage::WifiDone(result)) => {
                        ui.connect_btn.set_sensitive(true);
                        match result {
                            Ok(()) => ui.net_status.set_text("Wi-Fi connection requested. Use Test internet to check it."),
                            Err(error) => ui.net_status.set_text(&format!("Wi-Fi connection failed: {error}")),
                        }
                    }
                    Ok(FbMessage::CheckDone(ok)) => {
                        ui.net_status.set_text(if ok {
                            "Internet connection detected."
                        } else {
                            "No internet connection detected. You can continue setup and connect later."
                        });
                    }
                    Ok(FbMessage::Finished(result)) => {
                        match result {
                            Ok(log) => {
                                ui.finish_status.set_text("Setup complete. Restart the computer to use AetherOS.");
                                ui.finish_log.set_text(log.trim());
                                ui.finish_btn.set_label("Applied");
                                ui.restart_btn.set_sensitive(true);
                            }
                            Err(error) => {
                                ui.finish_status.set_text("Setup could not apply all settings. Review the error and try again.");
                                ui.finish_log.set_text(error.trim());
                                ui.finish_btn.set_label("Finish setup");
                                ui.finish_btn.set_sensitive(true);
                                ui.back.set_sensitive(true);
                                ui.next.set_sensitive(false);
                            }
                        }
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => return glib::ControlFlow::Break,
                }
            }
            glib::ControlFlow::Continue
        });
    }

    // Initial navigation state.
    for (i, (row, _, _)) in step_rows.iter().enumerate() {
        if i == 0 {
            row.add_css_class("current");
        }
    }
    stack.set_visible_child_name(PAGES[0]);
    window.set_child(Some(&root));
    window.present();
}

fn is_live_session() -> bool {
    // A real live session boots with boot=live from a squashfs overlay. An
    // installed system has a normal root filesystem (for example ext4), even if
    // live-boot left a /run/live/medium directory behind.
    let cmdline_live = fs::read_to_string("/proc/cmdline")
        .map(|cmdline| cmdline.split_whitespace().any(|word| word == "boot=live"))
        .unwrap_or(false);
    let overlay_root = fs::read_to_string("/proc/mounts")
        .map(|mounts| {
            mounts.lines().any(|line| {
                let mut fields = line.split_whitespace();
                fields.next();
                let mount_point = fields.next();
                let fs_type = fields.next();
                mount_point == Some("/") && matches!(fs_type, Some("overlay") | Some("aufs"))
            })
        })
        .unwrap_or(false);
    cmdline_live || overlay_root
}

fn main() {
    let autostart = std::env::args().any(|arg| arg == "--autostart");
    if autostart {
        // Never start on the live media and never start twice after setup.
        if is_live_session() || Path::new(DONE_MARKER).exists() {
            return;
        }
    }
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(build_ui);
    app.run();
}
