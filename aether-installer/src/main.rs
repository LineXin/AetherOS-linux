use gtk::prelude::*;
use gtk::{
    Application, ApplicationWindow, Box as GtkBox, Button, CheckButton, ComboBoxText, Entry,
    Label, Orientation, PasswordEntry, Stack, StackTransitionType,
};
use std::cell::Cell;
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::io::Write;
use std::time::Duration;

const PAGES: [&str; 9] = [
    "welcome", "region", "keyboard", "desktop", "disk",
    "about", "network", "install", "finish",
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
    let page = GtkBox::new(Orientation::Vertical, 14);
    page.set_margin_top(26);
    page.set_margin_bottom(26);
    page.set_margin_start(32);
    page.set_margin_end(32);
    page.append(&heading(title));
    page.append(&paragraph(description));
    page
}

fn combo(page: &GtkBox, title: &str, values: &[&str]) -> ComboBoxText {
    page.append(&paragraph(title));
    let widget = ComboBoxText::new();
    for value in values {
        widget.append_text(value);
    }
    widget.set_active(Some(0));
    page.append(&widget);
    widget
}

fn text_entry(page: &GtkBox, title: &str, placeholder: &str) -> Entry {
    page.append(&paragraph(title));
    let entry = Entry::new();
    entry.set_placeholder_text(Some(placeholder));
    page.append(&entry);
    entry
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
    desktop: ComboBoxText,
    disk: ComboBoxText,
    clean: CheckButton,
    dual: CheckButton,
    manual: CheckButton,
    root_partition: Entry,
    efi_partition: Entry,
    confirmation: Entry,
    disk_status: Label,
    username: Entry,
    hostname: Entry,
    password: PasswordEntry,
    password_confirm: PasswordEntry,
}

fn selected(widget: &ComboBoxText) -> String {
    widget.active_text().map(|v| v.to_string()).unwrap_or_default()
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

fn build_ui(app: &Application) {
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
    let version = Label::new(Some("0.2.0"));
    version.add_css_class("muted");
    header.append(&version);
    root.append(&header);

    let stack = Stack::new();
    stack.set_transition_type(StackTransitionType::SlideLeftRight);
    stack.set_transition_duration(180);
    stack.set_hexpand(true);
    stack.set_vexpand(true);

    let welcome = page_box(
        "Welcome to AetherOS",
        "A clean, refined Linux experience. This wizard will guide you through installing AetherOS on your computer.",
    );
    welcome.append(&heading("PURE. FAST. REFINED."));
    stack.add_named(&welcome, Some(PAGES[0]));

    let region = page_box("Language and time", "Choose the language and time zone for your new system.");
    let language = combo(&region, "Language", &["English (US)", "Русский", "Қазақша"]);
    let timezone = combo(&region, "Time zone", &["Asia/Almaty", "Asia/Qostanay", "Etc/UTC"]);
    combo(&region, "Clock format", &["24-hour", "12-hour"]);
    stack.add_named(&region, Some(PAGES[1]));

    let keyboard_page = page_box("Keyboard layout", "Choose the keyboard layout used after installation.");
    let keyboard = combo(&keyboard_page, "Layout", &["English (US)", "Русский", "Қазақша"]);
    stack.add_named(&keyboard_page, Some(PAGES[2]));

    let desktop_page = page_box("Choose your desktop", "Select the desktop environment to install.");
    let desktop = combo(&desktop_page, "Desktop environment", &["XFCE", "GNOME", "i3"]);
    stack.add_named(&desktop_page, Some(PAGES[3]));

    let disk_page = page_box(
        "Disk setup",
        "Clean installation erases the selected disk. Dual Boot and Manual require an already-created Linux root partition and an existing EFI System Partition.",
    );
    let disk = combo(&disk_page, "Target disk (clean install)", &[]);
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

    disk_page.append(&paragraph("Installation mode"));
    let clean = CheckButton::with_label("Clean installation — erase entire selected disk");
    clean.set_active(true);
    let dual = CheckButton::with_label("Dual Boot — use a dedicated, already-created Linux partition");
    dual.set_group(Some(&clean));
    let manual = CheckButton::with_label("Manual — specify existing root and EFI partitions");
    manual.set_group(Some(&clean));
    disk_page.append(&clean);
    disk_page.append(&dual);
    disk_page.append(&manual);

    let root_partition = text_entry(&disk_page, "Linux root partition (Dual Boot / Manual)", "Example: /dev/sda3");
    let efi_partition = text_entry(&disk_page, "Existing EFI System Partition", "Example: /dev/sda1");
    let confirmation = text_entry(&disk_page, "Destructive-operation confirmation", "Type ERASE /dev/sda or FORMAT /dev/sda3");
    let disk_status = paragraph("");
    disk_page.append(&disk_status);
    disk_page.append(&paragraph("The EFI partition is reused and is never formatted in Dual Boot or Manual mode. The selected Linux root partition will be formatted."));
    stack.add_named(&disk_page, Some(PAGES[4]));

    let about = page_box(
        "About AetherOS",
        "AetherOS is an independent Debian-based Linux distribution focused on a clean, fast and refined desktop experience.",
    );
    about.append(&heading("The developers"));
    about.append(&paragraph("LineXin — Founder and lead developer of AetherOS."));
    about.append(&paragraph("Kilib1k — Developer and collaborator; proposed the idea of creating a native AetherOS installer."));
    stack.add_named(&about, Some(PAGES[5]));

    let network = page_box(
        "Internet connection",
        "An internet connection downloads a fresh Debian base. Without internet, the installer can copy the selected desktop from this live ISO, provided that desktop is already included in the image.",
    );
    let network_status = paragraph("Connection has not been checked yet.");
    let check_network = Button::with_label("Check connection");
    let network_status_clone = network_status.clone();
    check_network.connect_clicked(move |_| {
        let online = Command::new("curl")
            .args(["-fsSI", "--max-time", "5", "https://deb.debian.org/debian/"])
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        network_status_clone.set_text(if online {
            "Internet connection detected."
        } else {
            "No internet connection detected. You can continue, but installation cannot download the base system."
        });
    });
    network.append(&check_network);
    network.append(&network_status);
    stack.add_named(&network, Some(PAGES[6]));

    let install = page_box(
        "Review and install",
        "Check your choices. The installer will request administrator authorization, prepare the selected partitions, install Debian 13, configure your desktop and install the UEFI bootloader.",
    );
    let username = text_entry(&install, "Create user", "aether");
    let hostname = text_entry(&install, "Computer name", "aetheros");
    let password = PasswordEntry::new();
    install.append(&paragraph("Account password"));
    install.append(&password);
    let password_confirm = PasswordEntry::new();
    password_confirm.set_placeholder_text(Some("Repeat the password"));
    install.append(&paragraph("Confirm password"));
    install.append(&password_confirm);
    let install_status = paragraph("Ready when you are. No disk changes have been made.");
    install.append(&install_status);
    stack.add_named(&install, Some(PAGES[7]));

    let finish = page_box(
        "AetherOS installation complete",
        "AetherOS has been installed successfully. Remove the USB installation media and restart your computer.",
    );
    stack.add_named(&finish, Some(PAGES[8]));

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
    let close = Button::with_label("Close");
    let footer_spacer = GtkBox::new(Orientation::Horizontal, 0);
    footer_spacer.set_hexpand(true);
    footer.append(&back);
    footer.append(&footer_spacer);
    footer.append(&close);
    footer.append(&next);
    root.append(&footer);

    let selections = Rc::new(Selections {
        language, timezone, keyboard, desktop, disk, clean, dual, manual,
        root_partition, efi_partition, confirmation, disk_status, username, hostname,
        password, password_confirm,
    });

    let current = Rc::new(Cell::new(0usize));
    stack.set_visible_child_name(PAGES[0]);

    let stack_back = stack.clone();
    let current_back = current.clone();
    let next_back = next.clone();
    let back_back = back.clone();
    back.connect_clicked(move |_| {
        let index = current_back.get().saturating_sub(1);
        current_back.set(index);
        stack_back.set_visible_child_name(PAGES[index]);
        back_back.set_sensitive(index > 0);
        next_back.set_label(if index == 7 { "Install" } else if index == 8 { "Finish" } else { "Next" });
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
            back_next.set_sensitive(true);
            next_next.set_label(if new_index == 7 { "Install" } else { "Next" });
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
            back_next.set_sensitive(true);
            next_next.set_label("Next");
            return;
        }

        let username_value = s.username.text().to_string();
        let hostname_value = s.hostname.text().to_string();
        let password_value = s.password.text().to_string();
        let password_confirm_value = s.password_confirm.text().to_string();
        if username_value.is_empty() || hostname_value.is_empty() || password_value.is_empty() {
            status_next.set_text("Please enter a username, computer name and password.");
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
        let desktop = selected(&s.desktop);
        args.extend([
            username_value,
            hostname_value,
            timezone,
            desktop,
            locale.to_string(),
            keymap.to_string(),
            confirmation_value,
        ]);

        status_next.set_text("Authorizing and preparing installation… Do not power off the computer.");
        next_next.set_sensitive(false);
        back_next.set_sensitive(false);

        let (tx, rx) = std::sync::mpsc::channel::<Result<String, String>>();
        let password_for_thread = password_value.clone();
        std::thread::spawn(move || {
            let mut command = Command::new("pkexec");
            command.arg("/usr/local/bin/aether-install-engine").arg(mode);
            command.args(&args);
            command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
            let result = (|| -> Result<String, String> {
                let mut child = command.spawn().map_err(|e| format!("Could not start privileged installer: {e}"))?;
                if let Some(mut stdin) = child.stdin.take() {
                    stdin.write_all(password_for_thread.as_bytes()).map_err(|e| e.to_string())?;
                    stdin.write_all(b"\n").map_err(|e| e.to_string())?;
                }
                let output = child.wait_with_output().map_err(|e| e.to_string())?;
                if output.status.success() {
                    Ok(String::from_utf8_lossy(&output.stdout).to_string())
                } else {
                    let error = String::from_utf8_lossy(&output.stderr).trim().to_string();
                    Err(if error.is_empty() { "Installer exited with an error.".into() } else { error })
                }
            })();
            let _ = tx.send(result);
        });

        let stack_done = stack_next.clone();
        let current_done = current_next.clone();
        let status_done = status_next.clone();
        let next_done = next_next.clone();
        let back_done = back_next.clone();
        gtk::glib::timeout_add_local(Duration::from_millis(350), move || {
            match rx.try_recv() {
                Ok(Ok(message)) => {
                    status_done.set_text(if message.trim().is_empty() { "Installation completed successfully." } else { message.trim() });
                    current_done.set(8);
                    stack_done.set_visible_child_name(PAGES[8]);
                    next_done.set_sensitive(true);
                    next_done.set_label("Finish");
                    back_done.set_sensitive(false);
                    gtk::glib::ControlFlow::Break
                }
                Ok(Err(error)) => {
                    status_done.set_text(&format!("Installation stopped: {error}"));
                    next_done.set_sensitive(true);
                    back_done.set_sensitive(true);
                    gtk::glib::ControlFlow::Break
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => gtk::glib::ControlFlow::Continue,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    status_done.set_text("Installer process ended unexpectedly.");
                    next_done.set_sensitive(true);
                    back_done.set_sensitive(true);
                    gtk::glib::ControlFlow::Break
                }
            }
        });
        s.password.set_text("");
        s.password_confirm.set_text("");
    });

    back.set_sensitive(false);
    let window = ApplicationWindow::builder()
        .application(app)
        .title("Aether Installer")
        .default_width(920)
        .default_height(700)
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
