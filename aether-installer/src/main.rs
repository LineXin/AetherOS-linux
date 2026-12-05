use gtk::prelude::*;
use gtk::{Application, ApplicationWindow, Box as GtkBox, Button, ComboBoxText, Label, Orientation, Stack, StackTransitionType};
use std::process::Command;

const PAGES: [(&str, &str); 9] = [
    ("welcome", "Welcome to AetherOS"),
    ("region", "Language & time"),
    ("keyboard", "Keyboard layout"),
    ("desktop", "Choose your desktop"),
    ("disk", "Disk setup"),
    ("about", "About AetherOS"),
    ("network", "Internet connection"),
    ("install", "Install AetherOS"),
    ("finish", "Installation complete"),
];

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
    let page = GtkBox::new(Orientation::Vertical, 18);
    page.set_margin_top(28);
    page.set_margin_bottom(28);
    page.set_margin_start(32);
    page.set_margin_end(32);
    page.append(&heading(title));
    page.append(&paragraph(description));
    page
}

fn add_combo(page: &GtkBox, title: &str, values: &[&str]) {
    page.append(&paragraph(title));
    let combo = ComboBoxText::new();
    for value in values {
        combo.append_text(value);
    }
    combo.set_active(Some(0));
    page.append(&combo);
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
        .and_then(|value| value.as_array())
        .map(|devices| {
            devices.iter()
                .filter(|device| device.get("type").and_then(|v| v.as_str()) == Some("disk"))
                .map(|device| {
                    let name = device.get("name").and_then(|v| v.as_str()).unwrap_or("unknown");
                    let size = device.get("size").and_then(|v| v.as_str()).unwrap_or("unknown size");
                    let model = device.get("model").and_then(|v| v.as_str()).unwrap_or("").trim();
                    format!("/dev/{name} — {size} — {model}")
                })
                .collect()
        })
        .unwrap_or_default()
}

fn build_pages(stack: &Stack) {
    let welcome = page_box(
        "Welcome to AetherOS",
        "A clean, refined Linux experience. This wizard will guide you through configuring your system.",
    );
    welcome.append(&paragraph("PURE. FAST. REFINED."));
    stack.add_named(&welcome, Some(PAGES[0].0));

    let region = page_box(
        "Language and time",
        "Choose the language and time zone for your new installation.",
    );
    add_combo(&region, "Language", &["English (US)", "Русский", "Қазақша"]);
    add_combo(&region, "Time zone", &["Asia/Almaty", "Asia/Qostanay", "Etc/UTC"]);
    add_combo(&region, "Clock format", &["24-hour", "12-hour"]);
    stack.add_named(&region, Some(PAGES[1].0));

    let keyboard = page_box(
        "Keyboard layout",
        "Select the keyboard layout that will be used after installation.",
    );
    add_combo(&keyboard, "Layout", &["English (US)", "Russian", "Kazakh"]);
    stack.add_named(&keyboard, Some(PAGES[2].0));

    let desktop = page_box(
        "Choose your desktop",
        "Select the desktop environment for AetherOS.",
    );
    add_combo(&desktop, "Desktop environment", &["XFCE", "GNOME", "i3"]);
    stack.add_named(&desktop, Some(PAGES[3].0));

    let disk = page_box(
        "Choose an installation target",
        "Select a detected drive and an installation mode. This preview only reads disk information.",
    );
    let disk_picker = ComboBoxText::new();
    let available_disks = detected_disks();
    if available_disks.is_empty() {
        disk_picker.append_text("No disks detected");
        disk_picker.set_sensitive(false);
    } else {
        for device in &available_disks {
            disk_picker.append_text(device);
        }
        disk_picker.set_active(Some(0));
    }
    disk.append(&paragraph("Target disk"));
    disk.append(&disk_picker);

    disk.append(&paragraph("Installation mode"));
    let clean = gtk::CheckButton::with_label("Clean installation (erase selected disk)");
    clean.set_active(true);
    let dual = gtk::CheckButton::with_label("Install alongside another operating system (dual boot)");
    dual.set_group(Some(&clean));
    let manual = gtk::CheckButton::with_label("Manual partitioning");
    manual.set_group(Some(&clean));
    disk.append(&clean);
    disk.append(&dual);
    disk.append(&manual);
    disk.append(&paragraph("Disk writing is disabled in this preview. These choices are not applied and no partitions will be changed."));
    stack.add_named(&disk, Some(PAGES[4].0));

    let about = page_box(
        "A project built by its community",
        "AetherOS is an independent Linux project focused on a clean, fast and refined desktop experience. It is based on Debian.",
    );
    about.append(&heading("The developers"));
    about.append(&paragraph("LineXin — Founder and lead developer of AetherOS."));
    about.append(&paragraph("Kilib1k — Developer and collaborator on AetherOS, including the idea for a purpose-built installer."));
    stack.add_named(&about, Some(PAGES[5].0));

    let network = page_box(
        "Internet connection",
        "An internet connection is recommended for downloading packages and updates. You can continue without it, but some installation features may be unavailable.",
    );
    let status = Label::new(Some("Connection has not been checked yet."));
    status.set_xalign(0.0);
    let check = Button::with_label("Check connection");
    let status_clone = status.clone();
    check.connect_clicked(move |_| {
        let online = Command::new("curl")
            .args(["-Is", "--max-time", "4", "https://deb.debian.org"])
            .output()
            .map(|result| result.status.success())
            .unwrap_or(false);
        status_clone.set_text(if online {
            "Internet connection detected."
        } else {
            "No internet connection detected. You can continue offline."
        });
    });
    network.append(&check);
    network.append(&status);
    stack.add_named(&network, Some(PAGES[6].0));

    let install = page_box(
        "Ready to install",
        "Review your selections before continuing. The installation engine is not connected in this preview build, so this screen will not write to disks.",
    );
    install.append(&paragraph("The real installer backend must validate the target, prepare partitions, install the base system, configure the bootloader and verify the result before this step can be enabled."));
    stack.add_named(&install, Some(PAGES[7].0));

    let finish = page_box(
        "Thank you for trying AetherOS",
        "The installer interface preview has finished. No operating-system installation was performed.",
    );
    finish.append(&paragraph("You can close this window."));
    stack.add_named(&finish, Some(PAGES[8].0));
}

fn load_css() {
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

fn build_ui(app: &Application) {
    load_css();

    let root = GtkBox::new(Orientation::Vertical, 0);
    root.add_css_class("installer-root");

    let header = GtkBox::new(Orientation::Horizontal, 12);
    header.set_margin_top(18);
    header.set_margin_bottom(18);
    header.set_margin_start(24);
    header.set_margin_end(24);
    header.add_css_class("header");
    let brand = Label::new(Some("AETHER INSTALLER"));
    brand.add_css_class("brand");
    header.append(&brand);
    let spacer = GtkBox::new(Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    header.append(&spacer);
    let version = Label::new(Some("Preview 0.1.0"));
    version.add_css_class("muted");
    header.append(&version);
    root.append(&header);

    let stack = Stack::new();
    stack.set_transition_type(StackTransitionType::SlideLeftRight);
    stack.set_transition_duration(180);
    stack.set_hexpand(true);
    stack.set_vexpand(true);
    build_pages(&stack);
    root.append(&stack);

    let footer = GtkBox::new(Orientation::Horizontal, 12);
    footer.set_margin_top(16);
    footer.set_margin_bottom(18);
    footer.set_margin_start(24);
    footer.set_margin_end(24);
    footer.add_css_class("footer");

    let back = Button::with_label("Back");
    let next = Button::with_label("Next");
    next.add_css_class("suggested-action");
    let cancel = Button::with_label("Close");
    let footer_spacer = GtkBox::new(Orientation::Horizontal, 0);
    footer_spacer.set_hexpand(true);
    footer.append(&back);
    footer.append(&footer_spacer);
    footer.append(&cancel);
    footer.append(&next);
    root.append(&footer);

    let current = std::rc::Rc::new(std::cell::Cell::new(0usize));
    stack.set_visible_child_name(PAGES[0].0);

    let stack_back = stack.clone();
    let current_back = current.clone();
    let next_back = next.clone();
    let back_back = back.clone();
    back.connect_clicked(move |_| {
        let index = current_back.get().saturating_sub(1);
        current_back.set(index);
        stack_back.set_visible_child_name(PAGES[index].0);
        back_back.set_sensitive(index > 0);
        next_back.set_label(if index == PAGES.len() - 1 { "Finish" } else { "Next" });
    });

    let stack_next = stack.clone();
    let current_next = current.clone();
    let next_back = next.clone();
    let back_next = back.clone();
    next.connect_clicked(move |_| {
        let index = (current_next.get() + 1).min(PAGES.len() - 1);
        current_next.set(index);
        stack_next.set_visible_child_name(PAGES[index].0);
        back_next.set_sensitive(index > 0);
        next_back.set_label(if index == PAGES.len() - 1 { "Finish" } else { "Next" });
    });

    let app_clone = app.clone();
    cancel.connect_clicked(move |_| app_clone.quit());

    back.set_sensitive(false);

    let window = ApplicationWindow::builder()
        .application(app)
        .title("Aether Installer")
        .default_width(900)
        .default_height(620)
        .resizable(true)
        .child(&root)
        .build();
    window.present();
}

fn main() {
    let app = Application::builder()
        .application_id("org.aetheros.installer")
        .build();
    app.connect_activate(build_ui);
    app.run();
}
