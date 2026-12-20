use gtk4::gdk::Display;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4::{
    Align, Application, ApplicationWindow, Box as GtkBox, Button, CssProvider, Label,
    ListBox, ListBoxRow, Orientation, PolicyType, ScrolledWindow, SearchEntry, Separator, Stack,
    StackSidebar, StackTransitionType, STYLE_PROVIDER_PRIORITY_APPLICATION,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::process::Command;
use std::rc::Rc;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

const APP_ID: &str = "org.aetheros.AetherStore";
const HELPER: &str = "/usr/local/sbin/aetherstore-ctl";
const PAGE_SIZE: usize = 100;

// Every category maps to real Debian archive sections. `apt-cache dumpavail`
// reports the Section field of each package, so the catalog contains only
// packages that actually exist in the repositories configured on this system.
const CATEGORIES: [(&str, &[&str]); 11] = [
    ("All", &[]),
    ("Internet", &["net", "web", "mail", "comm", "news", "hamradio"]),
    ("Graphics", &["graphics"]),
    ("Office", &["editors", "office", "text"]),
    ("Development", &["devel", "interpreters", "compilers", "javascript", "python", "ruby", "perl", "java", "php", "rust", "golang", "electronics"]),
    ("Sound & Video", &["sound", "video"]),
    ("Games", &["games"]),
    ("System", &["admin", "gnome", "kde", "xfce", "x11", "shells", "kernel"]),
    ("Utilities", &["utils", "misc", "tex", "doc"]),
    ("Accessibility", &["accessibility"]),
    ("Science & Education", &["science", "math", "education", "astronomy", "biology", "chemistry", "physics"]),
];

#[derive(Clone)]
struct Pkg {
    name: String,
    version: String,
    section: String,
    summary: String,
    description: String,
    size_kb: u64,
}

struct ActionMessage {
    kind: String,
    ok: bool,
    output: String,
}

struct App {
    catalog: Vec<Pkg>,
    installed: HashMap<String, String>,
    upgradable: HashMap<String, (String, String)>,
    category: usize,
    search: String,
    limit: usize,
    selected: Option<String>,
    busy: bool,
    // widgets
    category_list: ListBox,
    explore_list: ListBox,
    explore_more: Button,
    explore_status: Label,
    installed_list: ListBox,
    installed_status: Label,
    updates_list: ListBox,
    updates_status: Label,
    detail_name: Label,
    detail_meta: Label,
    detail_desc: Label,
    detail_button: Button,
    detail_box: GtkBox,
    status: Label,
    log: Label,
    refresh_button: Button,
    upgrade_all_button: Button,
    sender: mpsc::Sender<ActionMessage>,
}

fn run_capture(program: &str, args: &[String], envs: &[(&str, &str)]) -> (bool, String, String) {
    let mut command = Command::new(program);
    command.args(args);
    for (key, value) in envs {
        command.env(key, value);
    }
    match command.output() {
        Ok(out) => (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).to_string(),
            String::from_utf8_lossy(&out.stderr).to_string(),
        ),
        Err(error) => (false, String::new(), format!("Could not start {program}: {error}")),
    }
}

fn parse_dumpavail(text: &str) -> Vec<Pkg> {
    let mut packages = Vec::new();
    for stanza in text.split("\n\n") {
        let mut name = String::new();
        let mut version = String::new();
        let mut section = String::new();
        let mut summary = String::new();
        let mut description_lines: Vec<String> = Vec::new();
        let mut size_kb = 0u64;
        let mut priority = String::new();
        let mut essential = false;
        let mut reading_description = false;

        for line in stanza.lines() {
            if let Some(rest) = line.strip_prefix(' ') {
                if reading_description && !rest.trim().is_empty() {
                    let cleaned = rest.trim();
                    if cleaned != "." {
                        description_lines.push(cleaned.to_string());
                    }
                } else if reading_description && rest.trim() == "." {
                    description_lines.push(String::new());
                }
                continue;
            }
            reading_description = false;
            let Some((key, value)) = line.split_once(':') else { continue; };
            let value = value.trim();
            match key {
                "Package" => name = value.to_string(),
                "Version" => version = value.to_string(),
                "Section" => section = value.split('/').next().unwrap_or("").to_string(),
                "Priority" => priority = value.to_string(),
                "Essential" => essential = value.eq_ignore_ascii_case("yes"),
                "Installed-Size" => size_kb = value.parse().unwrap_or(0),
                "Description" => {
                    summary = value.to_string();
                    reading_description = true;
                }
                _ => {}
            }
        }
        if name.is_empty() || summary.is_empty() || section.is_empty() {
            continue;
        }
        if essential || priority == "required" {
            continue;
        }
        // The catalog lists applications and user-facing tools, not libraries,
        // development headers, debug symbols or documentation packages.
        if name.starts_with("lib")
            || name.ends_with("-dev")
            || name.ends_with("-dbg")
            || name.ends_with("-dbgsym")
            || name.ends_with("-doc")
            || name.ends_with("-common")
            || name.ends_with("-data")
            || name.ends_with("-locale")
            || name.ends_with("-l10n")
            || name.ends_with("-i18n")
            || name.ends_with("-tests")
            || name.ends_with("-examples")
        {
            continue;
        }
        let in_catalog = CATEGORIES
            .iter()
            .skip(1)
            .any(|(_, sections)| sections.contains(&section.as_str()));
        if !in_catalog {
            continue;
        }
        packages.push(Pkg {
            name,
            version,
            section,
            summary,
            description: description_lines.join("\n"),
            size_kb,
        });
    }
    packages.sort_by(|a, b| a.name.cmp(&b.name));
    packages.dedup_by(|a, b| a.name == b.name);
    packages
}

fn load_catalog() -> Result<Vec<Pkg>, String> {
    let (ok, stdout, stderr) = run_capture("apt-cache", &["dumpavail".to_string()], &[("LC_ALL", "C")]);
    if !ok {
        return Err(format!("Could not read the package catalog with apt-cache: {}", stderr.trim()));
    }
    let packages = parse_dumpavail(&stdout);
    if packages.is_empty() {
        return Err("The package catalog is empty. Check that APT package lists exist (refresh the lists) and that sources.list is configured.".into());
    }
    Ok(packages)
}

fn load_installed() -> HashMap<String, String> {
    let format = "${Package}\t${Status}\t${Version}\n".to_string();
    let (ok, stdout, _) = run_capture("dpkg-query", &["-W".into(), format!("-f={format}")], &[]);
    let mut installed = HashMap::new();
    if !ok {
        return installed;
    }
    for line in stdout.lines() {
        let mut fields = line.split('\t');
        let Some(name) = fields.next() else { continue; };
        let Some(status) = fields.next() else { continue; };
        let Some(version) = fields.next() else { continue; };
        if status.contains("installed") && !status.contains("not-installed") {
            installed.insert(name.to_string(), version.to_string());
        }
    }
    installed
}

fn load_upgradable() -> Result<HashMap<String, (String, String)>, String> {
    let (ok, stdout, stderr) = run_capture(
        "apt-get",
        &["-s".into(), "-o".into(), "Debug::NoLocking=1".into(), "upgrade".into()],
        &[("LC_ALL", "C"), ("DEBIAN_FRONTEND", "noninteractive")],
    );
    if !ok {
        return Err(format!("Could not calculate available updates: {}", stderr.trim()));
    }
    let mut result = HashMap::new();
    for line in stdout.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("Inst ") else { continue; };
        let Some(name) = rest.split_whitespace().next() else { continue; };
        let (old, candidate) = if let Some(open) = rest.find('[') {
            let old = rest[open + 1..].split(']').next().unwrap_or("").to_string();
            let after = rest.split(']').nth(1).unwrap_or("");
            let candidate = after
                .trim_start()
                .trim_start_matches('(')
                .split_whitespace()
                .next()
                .unwrap_or("")
                .to_string();
            (old, candidate)
        } else if let Some(open) = rest.find('(') {
            let candidate = rest[open + 1..].split_whitespace().next().unwrap_or("").to_string();
            (String::new(), candidate)
        } else {
            continue;
        };
        result.insert(name.to_string(), (old, candidate));
    }
    Ok(result)
}

fn category_matches(pkg: &Pkg, category: usize) -> bool {
    if category == 0 {
        return true;
    }
    CATEGORIES
        .get(category)
        .map(|(_, sections)| sections.contains(&pkg.section.as_str()))
        .unwrap_or(false)
}

fn matches_search(pkg: &Pkg, search: &str) -> bool {
    if search.is_empty() {
        return true;
    }
    let needle = search.to_lowercase();
    pkg.name.to_lowercase().contains(&needle)
        || pkg.summary.to_lowercase().contains(&needle)
        || pkg.section.to_lowercase().contains(&needle)
}

fn label(text: &str, class: &str) -> Label {
    let l = Label::new(Some(text));
    l.set_xalign(0.0);
    if !class.is_empty() {
        l.add_css_class(class);
    }
    l
}

fn clear_list(list: &ListBox) {
    while let Some(child) = list.first_child() {
        list.remove(&child);
    }
}

fn clickable_row(name: &str, subtitle: &str, trailing: Option<Button>) -> ListBoxRow {
    let row = ListBoxRow::new();
    row.set_activatable(trailing.is_none());
    let hbox = GtkBox::new(Orientation::Horizontal, 10);
    hbox.set_margin_top(7);
    hbox.set_margin_bottom(7);
    hbox.set_margin_start(10);
    hbox.set_margin_end(10);
    let texts = GtkBox::new(Orientation::Vertical, 2);
    texts.set_hexpand(true);
    texts.append(&label(name, "pkg-name"));
    let sub = label(subtitle, "pkg-summary");
    sub.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    sub.set_max_width_chars(64);
    texts.append(&sub);
    hbox.append(&texts);
    if let Some(button) = trailing {
        hbox.append(&button);
    }
    row.set_child(Some(&hbox));
    row
}

impl App {
    fn find_pkg(&self, name: &str) -> Option<Pkg> {
        self.catalog.iter().find(|p| p.name == name).cloned()
    }

    fn send_action(&mut self, kind: &str, program: &str, args: Vec<String>) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.refresh_button.set_sensitive(false);
        self.upgrade_all_button.set_sensitive(false);
        self.status.set_text(&format!("Working: {kind}…"));
        self.log.set_text("");
        let tx = self.sender.clone();
        let kind_owned = kind.to_string();
        let program = program.to_string();
        thread::spawn(move || {
            let (ok, stdout, stderr) = run_capture(&program, &args, &[("LC_ALL", "C")]);
            let mut output = String::new();
            let stdout = stdout.trim();
            let stderr = stderr.trim();
            if !stdout.is_empty() {
                output.push_str(stdout);
            }
            if !stderr.is_empty() {
                if !output.is_empty() {
                    output.push('\n');
                }
                output.push_str(stderr);
            }
            let _ = tx.send(ActionMessage { kind: kind_owned, ok, output });
        });
    }

    fn helper_action(&mut self, kind: &str, args: &[&str]) {
        let mut full = vec![HELPER.to_string()];
        full.extend(args.iter().map(|s| s.to_string()));
        self.send_action(kind, "sudo", {
            let mut v = vec!["-n".to_string()];
            v.extend(full);
            v
        });
    }

    fn install(&mut self, name: &str) {
        self.status.set_text(&format!("Installing {name}…"));
        self.helper_action(&format!("installed:{name}"), &["install", name]);
    }

    fn remove(&mut self, name: &str) {
        self.status.set_text(&format!("Removing {name}…"));
        self.helper_action(&format!("removed:{name}"), &["remove", name]);
    }

    fn upgrade(&mut self, name: &str) {
        self.status.set_text(&format!("Upgrading {name}…"));
        self.helper_action(&format!("upgraded:{name}"), &["upgrade", name]);
    }

    fn upgrade_all(&mut self) {
        self.status.set_text("Upgrading all packages…");
        self.helper_action("upgraded:all", &["upgrade"]);
    }

    fn refresh_lists(&mut self) {
        self.status.set_text("Refreshing package lists…");
        self.helper_action("refreshed-lists", &["refresh"]);
    }

    fn reload_state(&mut self) {
        self.installed = load_installed();
        self.upgradable = load_upgradable().unwrap_or_default();
        if self.catalog.is_empty() {
            match load_catalog() {
                Ok(catalog) => self.catalog = catalog,
                Err(error) => self.status.set_text(&error),
            }
        }
    }

    fn render_categories(&self) {
        clear_list(&self.category_list);
        for (index, (name, _)) in CATEGORIES.iter().enumerate() {
            let row = ListBoxRow::new();
            let hbox = GtkBox::new(Orientation::Horizontal, 8);
            hbox.set_margin_top(8);
            hbox.set_margin_bottom(8);
            hbox.set_margin_start(10);
            hbox.set_margin_end(10);
            hbox.append(&label(name, "category-name"));
            row.set_child(Some(&hbox));
            self.category_list.append(&row);
            if index == self.category {
                self.category_list.select_row(Some(&row));
            }
        }
    }

    fn render_explore(&mut self) {
        clear_list(&self.explore_list);
        // A search covers the whole catalog, not only the selected category.
        let results: Vec<&Pkg> = self
            .catalog
            .iter()
            .filter(|p| {
                if self.search.is_empty() {
                    category_matches(p, self.category)
                } else {
                    matches_search(p, &self.search)
                }
            })
            .collect();
        let total = results.len();
        let title = CATEGORIES.get(self.category).map(|(name, _)| *name).unwrap_or("All");
        if total == 0 {
            self.explore_status.set_text(&format!("No packages found in {title}. Try another category or search."));
            self.explore_more.set_visible(false);
            return;
        }
        let shown = total.min(self.limit);
        for pkg in &results[..shown] {
            let subtitle = match self.installed.get(&pkg.name) {
                Some(version) => format!("Installed {version}  ·  {}", pkg.summary),
                None => format!("{}  ·  {}", pkg.version, pkg.summary),
            };
            let row = clickable_row(&pkg.name, &subtitle, None);
            row.set_widget_name(&pkg.name);
            self.explore_list.append(&row);
        }
        self.explore_status.set_text(&format!(
            "Showing {shown} of {total} packages{}.",
            if self.search.is_empty() { format!(" in {title}") } else { format!(" matching \"{}\"", self.search) }
        ));
        self.explore_more.set_visible(shown < total);
    }

    fn render_installed(&mut self) {
        clear_list(&self.installed_list);
        let mut items: Vec<&Pkg> = self
            .catalog
            .iter()
            .filter(|p| self.installed.contains_key(&p.name))
            .filter(|p| matches_search(p, &self.search))
            .collect();
        items.sort_by(|a, b| a.name.cmp(&b.name));
        self.installed_status.set_text(&format!("{} installed applications.", items.len()));
        if items.is_empty() {
            self.installed_status.set_text("No installed applications from the catalog were found. Install something from Explore.");
            return;
        }
        for pkg in items {
            let version = self.installed.get(&pkg.name).cloned().unwrap_or_default();
            let remove = Button::with_label("Remove");
            remove.add_css_class("destructive-action");
            let name = pkg.name.clone();
            let sender = self.sender.clone();
            remove.connect_clicked(move |_| {
                let _ = sender.send(ActionMessage { kind: format!("request-remove:{name}"), ok: true, output: String::new() });
            });
            let row = clickable_row(&pkg.name, &format!("{version}  ·  {}", pkg.summary), Some(remove));
            self.installed_list.append(&row);
        }
    }

    fn render_updates(&mut self) {
        clear_list(&self.updates_list);
        let mut names: Vec<&String> = self.upgradable.keys().collect();
        names.sort();
        self.upgrade_all_button.set_sensitive(!names.is_empty() && !self.busy);
        if names.is_empty() {
            self.updates_status.set_text("No available updates. Select Refresh Lists to check the repositories again.");
            return;
        }
        self.updates_status.set_text(&format!("{} packages can be updated.", names.len()));
        for name in names {
            let (old, candidate) = self.upgradable.get(name).cloned().unwrap_or_default();
            let upgrade = Button::with_label("Upgrade");
            upgrade.add_css_class("suggested-action");
            let pkg_name = name.clone();
            let sender = self.sender.clone();
            upgrade.connect_clicked(move |_| {
                let _ = sender.send(ActionMessage { kind: format!("request-upgrade:{pkg_name}"), ok: true, output: String::new() });
            });
            let subtitle = if old.is_empty() {
                format!("New version {candidate}")
            } else {
                format!("{old} → {candidate}")
            };
            let row = clickable_row(name, &subtitle, Some(upgrade));
            self.updates_list.append(&row);
        }
    }

    fn render_details(&mut self) {
        let Some(name) = self.selected.clone() else {
            self.detail_name.set_text("Select an application");
            self.detail_meta.set_text("Choose a package from the list to see its description and available action.");
            self.detail_desc.set_text("");
            self.detail_button.set_visible(false);
            return;
        };
        let Some(pkg) = self.find_pkg(&name) else {
            self.detail_box.set_visible(false);
            return;
        };
        self.detail_box.set_visible(true);
        self.detail_name.set_text(&pkg.name);
        let installed_version = self.installed.get(&pkg.name).cloned();
        let mut meta = format!("Version {}  ·  Category: {}", pkg.version, pkg.section);
        if let Some(v) = installed_version.as_deref() {
            meta.push_str(&format!("  ·  Installed: {v}"));
        }
        if pkg.size_kb > 0 {
            meta.push_str(&format!("  ·  Download size: {:.1} MiB", pkg.size_kb as f64 / 1024.0));
        }
        self.detail_meta.set_text(&meta);
        let description = if pkg.description.is_empty() { pkg.summary.clone() } else { pkg.description.clone() };
        self.detail_desc.set_text(&description);
        self.detail_button.set_visible(true);
        if self.upgradable.contains_key(&pkg.name) {
            self.detail_button.set_label("Upgrade");
            self.detail_button.remove_css_class("destructive-action");
            self.detail_button.add_css_class("suggested-action");
        } else if installed_version.is_some() {
            self.detail_button.set_label("Remove");
            self.detail_button.remove_css_class("suggested-action");
            self.detail_button.add_css_class("destructive-action");
        } else {
            self.detail_button.set_label("Install");
            self.detail_button.remove_css_class("destructive-action");
            self.detail_button.add_css_class("suggested-action");
        }
        self.detail_button.set_sensitive(!self.busy);
    }

    fn render_all(&mut self) {
        self.render_explore();
        self.render_installed();
        self.render_updates();
        self.render_details();
    }
}

fn install_css() {
    let css = CssProvider::new();
    css.load_from_data(
        "
        window { background: @theme_bg_color; color: @theme_fg_color; }
        .topbar { background: @theme_base_color; border-bottom: 1px solid alpha(@theme_fg_color, 0.12); }
        .brand-mark { background: #e96f4b; color: #ffffff; border-radius: 10px; min-width: 34px; min-height: 34px; font-weight: 900; font-size: 18px; }
        .brand-name { font-size: 17px; font-weight: 800; }
        .eyebrow { font-size: 9px; letter-spacing: 1.4px; color: alpha(@theme_fg_color, 0.62); }
        .page-title { font-size: 20px; font-weight: 800; }
        .card { background: alpha(@theme_fg_color, 0.05); border: 1px solid alpha(@theme_fg_color, 0.12); border-radius: 12px; padding: 14px; }
        .pkg-name { font-weight: 700; }
        .pkg-summary { font-size: 12px; color: alpha(@theme_fg_color, 0.68); }
        .category-name { font-weight: 600; }
        .detail-title { font-size: 18px; font-weight: 800; }
        .secondary { font-size: 12px; color: alpha(@theme_fg_color, 0.68); }
        .status { font-size: 12px; color: alpha(@theme_fg_color, 0.75); }
        .log { font-family: monospace; font-size: 11px; }
        list { background: transparent; }
        list row { border-radius: 8px; }
        stacksidebar row { padding: 7px 8px; border-radius: 8px; }
        button.suggested-action { background: #e96f4b; color: #ffffff; border: none; font-weight: 700; }
        button.suggested-action:hover { background: #f17850; }
        ",
    );
    if let Some(display) = Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &css,
            STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

fn build_list_page(stack: &Stack, name: &str, title: &str) -> (GtkBox, ListBox, Label) {
    let page = GtkBox::new(Orientation::Vertical, 12);
    page.set_margin_top(18);
    page.set_margin_bottom(18);
    page.set_margin_start(22);
    page.set_margin_end(22);
    page.append(&label(title, "page-title"));
    let status = label("", "status");
    status.set_wrap(true);
    page.append(&status);
    let list = ListBox::new();
    list.add_css_class("boxed-list");
    list.set_selection_mode(gtk4::SelectionMode::None);
    let scroll = ScrolledWindow::new();
    scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
    scroll.set_vexpand(true);
    scroll.set_child(Some(&list));
    page.append(&scroll);
    stack.add_titled(&page, Some(name), title);
    (page, list, status)
}

fn build_ui(app: &Application) {
    install_css();
    let (tx, rx) = mpsc::channel::<ActionMessage>();

    let window = ApplicationWindow::builder()
        .application(app)
        .title("AetherStore Beta")
        .default_width(1180)
        .default_height(740)
        .build();

    let root = GtkBox::new(Orientation::Vertical, 0);
    let topbar = GtkBox::new(Orientation::Horizontal, 12);
    topbar.add_css_class("topbar");
    topbar.set_margin_top(10);
    topbar.set_margin_bottom(10);
    topbar.set_margin_start(16);
    topbar.set_margin_end(16);

    let mark = Label::new(Some("A"));
    mark.add_css_class("brand-mark");
    topbar.append(&mark);
    let brand = GtkBox::new(Orientation::Vertical, 0);
    brand.append(&label("AetherStore", "brand-name"));
    brand.append(&label("BETA  ·  DEBIAN PACKAGES", "eyebrow"));
    topbar.append(&brand);

    let search = SearchEntry::new();
    search.set_hexpand(true);
    search.set_placeholder_text(Some("Search applications by name or description…"));
    topbar.append(&search);

    let refresh_button = Button::with_label("Refresh Lists");
    refresh_button.set_tooltip_text(Some("Run apt-get update to refresh the package lists"));
    topbar.append(&refresh_button);
    root.append(&topbar);

    let body = GtkBox::new(Orientation::Horizontal, 0);
    body.set_vexpand(true);

    let sidebar = GtkBox::new(Orientation::Vertical, 8);
    sidebar.set_size_request(190, -1);
    sidebar.set_margin_top(14);
    sidebar.set_margin_bottom(12);
    sidebar.set_margin_start(10);
    sidebar.set_margin_end(8);
    let stack = Stack::new();
    stack.set_transition_type(StackTransitionType::Crossfade);
    stack.set_transition_duration(120);
    stack.set_hexpand(true);
    stack.set_vexpand(true);
    let sidebar_nav = StackSidebar::new();
    sidebar_nav.set_stack(&stack);
    sidebar.append(&sidebar_nav);
    body.append(&sidebar);
    body.append(&Separator::new(Orientation::Vertical));

    // Explore page: category list + package list + details panel.
    let explore = GtkBox::new(Orientation::Vertical, 10);
    explore.set_margin_top(14);
    explore.set_margin_bottom(14);
    explore.set_margin_start(16);
    explore.set_margin_end(16);
    let explore_title = label("Explore applications", "page-title");
    explore.append(&explore_title);
    let explore_body = GtkBox::new(Orientation::Horizontal, 12);
    explore_body.set_vexpand(true);

    let category_list = ListBox::new();
    category_list.set_selection_mode(gtk4::SelectionMode::Single);
    let category_scroll = ScrolledWindow::new();
    category_scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
    category_scroll.set_size_request(170, -1);
    category_scroll.set_child(Some(&category_list));
    explore_body.append(&category_scroll);

    let center = GtkBox::new(Orientation::Vertical, 8);
    center.set_hexpand(true);
    let explore_status = label("Loading the package catalog…", "status");
    explore_status.set_wrap(true);
    center.append(&explore_status);
    let explore_list = ListBox::new();
    explore_list.set_selection_mode(gtk4::SelectionMode::Single);
    let explore_scroll = ScrolledWindow::new();
    explore_scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
    explore_scroll.set_vexpand(true);
    explore_scroll.set_child(Some(&explore_list));
    center.append(&explore_scroll);
    let explore_more = Button::with_label("Show more");
    explore_more.set_halign(Align::Center);
    explore_more.set_visible(false);
    center.append(&explore_more);
    explore_body.append(&center);

    let detail_box = GtkBox::new(Orientation::Vertical, 10);
    detail_box.add_css_class("card");
    detail_box.set_size_request(320, -1);
    detail_box.set_valign(Align::Start);
    let detail_name = label("Select an application", "detail-title");
    detail_name.set_wrap(true);
    let detail_meta = label("", "secondary");
    detail_meta.set_wrap(true);
    let detail_scroll = ScrolledWindow::new();
    detail_scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
    detail_scroll.set_max_content_height(360);
    detail_scroll.set_propagate_natural_height(true);
    let detail_desc = label("", "detail-desc");
    detail_desc.set_wrap(true);
    detail_desc.set_max_width_chars(42);
    detail_scroll.set_child(Some(&detail_desc));
    let detail_button = Button::with_label("Install");
    detail_button.add_css_class("suggested-action");
    detail_button.set_halign(Align::Start);
    detail_button.set_visible(false);
    detail_box.append(&detail_name);
    detail_box.append(&detail_meta);
    detail_box.append(&Separator::new(Orientation::Horizontal));
    detail_box.append(&detail_scroll);
    detail_box.append(&detail_button);
    explore_body.append(&detail_box);
    explore.append(&explore_body);
    stack.add_titled(&explore, Some("explore"), "Explore");

    let (_, installed_list, installed_status) = build_list_page(&stack, "installed", "Installed applications");
    let (updates_page, updates_list, updates_status) = build_list_page(&stack, "updates", "Updates");
    let upgrade_all_button = Button::with_label("Upgrade All");
    upgrade_all_button.add_css_class("suggested-action");
    upgrade_all_button.set_halign(Align::Start);
    // Insert the Upgrade All button above the list on the Updates page.
    updates_page.insert_child_after(&upgrade_all_button, Some(&updates_status));

    body.append(&stack);

    let bottom = GtkBox::new(Orientation::Vertical, 4);
    bottom.set_margin_top(6);
    bottom.set_margin_bottom(8);
    bottom.set_margin_start(18);
    bottom.set_margin_end(18);
    let status = label("Starting AetherStore…", "status");
    status.set_wrap(true);
    let log = label("", "log");
    log.set_wrap(true);
    log.set_xalign(0.0);
    bottom.append(&status);
    bottom.append(&log);
    root.append(&body);
    root.append(&Separator::new(Orientation::Horizontal));
    root.append(&bottom);

    let state = Rc::new(RefCell::new(App {
        catalog: Vec::new(),
        installed: HashMap::new(),
        upgradable: HashMap::new(),
        category: 0,
        search: String::new(),
        limit: PAGE_SIZE,
        selected: None,
        busy: false,
        category_list: category_list.clone(),
        explore_list: explore_list.clone(),
        explore_more: explore_more.clone(),
        explore_status: explore_status.clone(),
        installed_list: installed_list.clone(),
        installed_status: installed_status.clone(),
        updates_list: updates_list.clone(),
        updates_status: updates_status.clone(),
        upgrade_all_button: upgrade_all_button.clone(),
        detail_name,
        detail_meta,
        detail_desc,
        detail_button: detail_button.clone(),
        detail_box: detail_box.clone(),
        status,
        log,
        refresh_button: refresh_button.clone(),
        sender: tx.clone(),
    }));

    // Category selection.
    {
        let state_c = state.clone();
        category_list.connect_row_selected(move |_, row| {
            let Some(row) = row else { return; };
            let index = row.index() as usize;
            let mut s = state_c.borrow_mut();
            if s.category == index {
                return;
            }
            s.category = index;
            s.limit = PAGE_SIZE;
            s.render_explore();
        });
    }

    // Package selection opens details.
    {
        let state_c = state.clone();
        explore_list.connect_row_selected(move |_, row| {
            let Some(row) = row else { return; };
            let name = row.widget_name().to_string();
            if name.is_empty() {
                return;
            }
            let mut s = state_c.borrow_mut();
            s.selected = Some(name);
            s.render_details();
        });
    }

    {
        let state_c = state.clone();
        explore_more.connect_clicked(move |_| {
            let mut s = state_c.borrow_mut();
            s.limit += PAGE_SIZE;
            s.render_explore();
        });
    }

    // Detail action button.
    {
        let state_c = state.clone();
        detail_button.connect_clicked(move |_| {
            let action = {
                let s = state_c.borrow();
                let Some(name) = s.selected.clone() else { return; };
                if s.upgradable.contains_key(&name) {
                    Some(("upgrade", name))
                } else if s.installed.contains_key(&name) {
                    Some(("remove", name))
                } else {
                    Some(("install", name))
                }
            };
            if let Some((kind, name)) = action {
                match kind {
                    "upgrade" => state_c.borrow_mut().upgrade(&name),
                    "remove" => state_c.borrow_mut().remove(&name),
                    _ => state_c.borrow_mut().install(&name),
                }
            }
        });
    }

    {
        let state_c = state.clone();
        refresh_button.connect_clicked(move |_| {
            state_c.borrow_mut().refresh_lists();
        });
    }

    {
        let state_c = state.clone();
        upgrade_all_button.connect_clicked(move |_| {
            state_c.borrow_mut().upgrade_all();
        });
    }

    {
        let state_c = state.clone();
        search.connect_search_changed(move |entry| {
            let text = entry.text().to_string();
            let mut s = state_c.borrow_mut();
            s.search = text;
            s.limit = PAGE_SIZE;
            s.render_explore();
            s.render_installed();
        });
    }

    // Initial load runs off the GTK main thread.
    {
        let state_c = state.clone();
        state_c.borrow_mut().render_categories();
        state_c.borrow_mut().render_explore();
        let tx_c = tx.clone();
        thread::spawn(move || {
            let (ok, stdout, stderr) = run_capture("apt-cache", &["dumpavail".to_string()], &[("LC_ALL", "C")]);
            let output = if ok {
                stdout
            } else {
                format!("ERROR:{stderr}")
            };
            let _ = tx_c.send(ActionMessage { kind: "catalog".into(), ok, output });
            let installed = load_installed();
            let upgradable = load_upgradable().unwrap_or_default();
            let mut payload = String::new();
            for (name, version) in &installed {
                payload.push_str(&format!("I\t{name}\t{version}\n"));
            }
            for (name, (old, candidate)) in &upgradable {
                payload.push_str(&format!("U\t{name}\t{old}\t{candidate}\n"));
            }
            let _ = tx_c.send(ActionMessage { kind: "state".into(), ok: true, output: payload });
        });
    }

    // Message pump.
    {
        let state_c = state.clone();
        glib::timeout_add_local(Duration::from_millis(120), move || {
            loop {
                let message = match rx.try_recv() {
                    Ok(message) => message,
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => return glib::ControlFlow::Break,
                };
                handle_message(&state_c, message);
            }
            glib::ControlFlow::Continue
        });
    }

    window.set_child(Some(&root));
    window.present();
}

fn handle_message(state: &Rc<RefCell<App>>, message: ActionMessage) {
    if let Some(name) = message.kind.strip_prefix("request-remove:") {
        state.borrow_mut().remove(name);
        return;
    }
    if let Some(name) = message.kind.strip_prefix("request-upgrade:") {
        state.borrow_mut().upgrade(name);
        return;
    }
    match message.kind.as_str() {
        "catalog" => {
            let mut s = state.borrow_mut();
            if message.ok {
                let packages = parse_dumpavail(&message.output);
                if packages.is_empty() {
                    s.catalog.clear();
                    s.status.set_text("The package catalog is empty. Check the configured APT repositories and select Refresh Lists.");
                } else {
                    s.catalog = packages;
                    s.status.set_text("Catalog loaded from the configured Debian repositories.");
                }
            } else {
                let detail = message.output.trim().trim_start_matches("ERROR:");
                s.status.set_text(&format!("Could not read the package catalog. {detail}"));
            }
            s.render_explore();
            s.render_installed();
            s.render_details();
        }
        "state" => {
            let mut s = state.borrow_mut();
            s.installed.clear();
            s.upgradable.clear();
            for line in message.output.lines() {
                let mut fields = line.split('\t');
                match fields.next() {
                    Some("I") => {
                        if let (Some(name), Some(version)) = (fields.next(), fields.next()) {
                            s.installed.insert(name.to_string(), version.to_string());
                        }
                    }
                    Some("U") => {
                        if let (Some(name), Some(old), Some(candidate)) = (fields.next(), fields.next(), fields.next()) {
                            s.upgradable.insert(name.to_string(), (old.to_string(), candidate.to_string()));
                        }
                    }
                    _ => {}
                }
            }
            s.render_all();
        }
        _ => {
            // A helper action finished.
            let mut s = state.borrow_mut();
            s.busy = false;
            s.refresh_button.set_sensitive(true);
            s.upgrade_all_button.set_sensitive(!s.upgradable.is_empty());
            let success_text = if message.ok {
                match message.kind.as_str() {
                    "refreshed-lists" => "Package lists refreshed.".to_string(),
                    kind if kind.starts_with("installed:") => format!("Installed {}.", &kind["installed:".len()..]),
                    kind if kind.starts_with("removed:") => format!("Removed {}.", &kind["removed:".len()..]),
                    "upgraded:all" => "All available updates were installed.".to_string(),
                    kind if kind.starts_with("upgraded:") => format!("Upgraded {}.", &kind["upgraded:".len()..]),
                    _ => "Done.".to_string(),
                }
            } else {
                format!("Operation failed ({}). See the details below.", message.kind)
            };
            s.status.set_text(&success_text);
            let log_text = message.output.clone();
            s.log.set_text(log_text.trim());
            s.reload_state();
            s.render_all();
        }
    }
}

fn main() {
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(build_ui);
    app.run();
}
