use gtk4::gdk::Display;
use gtk4::gio::ApplicationFlags;
use gtk4::prelude::*;
use gtk4::{
    Align, Application, ApplicationWindow, Box as GtkBox, Button, CssProvider, Image, Label,
    Orientation, STYLE_PROVIDER_PRIORITY_USER,
};
use std::cell::Cell;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;

const APP_ID: &str = "org.aetheros.Welcome";
const AETHERHUB_BIN: &str = "/usr/local/bin/aetherhub";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Lang {
    En,
    Ru,
}

struct Texts {
    title: &'static str,
    subtitle: &'static str,
    install_title: &'static str,
    install_desc: &'static str,
    install_btn: &'static str,
    hub_title: &'static str,
    hub_desc: &'static str,
    hub_btn: &'static str,
    close_btn: &'static str,
    live_badge: &'static str,
    installed_badge: &'static str,
}

const EN_TEXTS: Texts = Texts {
    title: "Welcome to AetherOS",
    subtitle: "Fast, clean Debian-based Linux with custom defaults.",
    install_title: "Install AetherOS to Disk",
    install_desc: "Launch the Aether Installer to install AetherOS to your disk.",
    install_btn: "Install System",
    hub_title: "AetherHub Settings",
    hub_desc: "Tune performance, services, network, and appearance.",
    hub_btn: "Open AetherHub",
    close_btn: "Close",
    live_badge: "Live Session",
    installed_badge: "Installed System",
};

const RU_TEXTS: Texts = Texts {
    title: "Добро пожаловать в AetherOS",
    subtitle: "Быстрый и чистый Linux на базе Debian с готовой настройкой.",
    install_title: "Установить AetherOS на диск",
    install_desc: "Запустить Aether Installer для установки AetherOS на диск.",
    install_btn: "Установить систему",
    hub_title: "Настройки AetherHub",
    hub_desc: "Управление производительностью, службами, сетью и темой.",
    hub_btn: "Открыть AetherHub",
    close_btn: "Закрыть",
    live_badge: "Live-сессия",
    installed_badge: "Установленная система",
};

fn texts_for(lang: Lang) -> &'static Texts {
    match lang {
        Lang::En => &EN_TEXTS,
        Lang::Ru => &RU_TEXTS,
    }
}

fn is_live() -> bool {
    // A real live session boots with boot=live from a squashfs overlay. An
    // installed system has a normal root filesystem (for example ext4), even if
    // live-boot left a /run/live/medium directory behind. Checking the root
    // filesystem keeps the "Install System" card out of installed systems.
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

fn done_file_path() -> Option<PathBuf> {
    env::var_os("HOME").map(|h| PathBuf::from(h).join(".config").join("aetheros-welcome.done"))
}

fn detect_lang() -> Lang {
    let lang_env = env::var("LC_ALL")
        .or_else(|_| env::var("LANG"))
        .unwrap_or_default();
    if lang_env.starts_with("ru") {
        Lang::Ru
    } else {
        Lang::En
    }
}

fn install_css() {
    let css = CssProvider::new();
    css.load_from_data(
        "
        window, .welcome-root { background: #11151d; color: #e8ebf2; }
        .card { background: #1c2330; border: 1px solid #2b3444; border-radius: 12px; padding: 16px; }
        .title { font-size: 24px; font-weight: 700; color: #f3f4f7; }
        .subtitle { font-size: 13px; color: #98a2b3; }
        .card-title { font-size: 15px; font-weight: 600; color: #f3f4f7; }
        .card-desc { font-size: 12px; color: #aab3c2; }
        .badge { background: #2b3545; color: #f3f4f7; border-radius: 999px; padding: 4px 10px; font-size: 11px; }
        button { background: #1c2330; color: #e8ebf2; border: 1px solid #2b3444; border-radius: 8px; padding: 8px 14px; }
        button:hover { background: #252e3f; }
        button.accent { background: #e96f4b; color: #ffffff; border-color: #e96f4b; font-weight: 600; }
        button.accent:hover { background: #f17850; }
        ",
    );
    if let Some(display) = Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &css,
            STYLE_PROVIDER_PRIORITY_USER,
        );
    }
}

fn spawn_installer() {
    if let Err(error) = Command::new("/usr/local/bin/aether-installer").spawn() {
        eprintln!("Failed to launch Aether Installer: {error}");
    }
}

fn build_ui(app: &Application) {
    let live = is_live();
    let lang = Rc::new(Cell::new(detect_lang()));

    let win = ApplicationWindow::builder()
        .application(app)
        .title("AetherOS Welcome")
        .default_width(620)
        .default_height(if live { 440 } else { 340 })
        .resizable(false)
        .build();

    let root = GtkBox::new(Orientation::Vertical, 16);
    root.add_css_class("welcome-root");
    root.set_margin_top(24);
    root.set_margin_bottom(24);
    root.set_margin_start(28);
    root.set_margin_end(28);

    // Top bar: badge + language switch
    let top = GtkBox::new(Orientation::Horizontal, 8);
    let badge_lbl = Label::new(None);
    badge_lbl.add_css_class("badge");
    top.append(&badge_lbl);

    let spacer = GtkBox::new(Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    top.append(&spacer);

    let lang_btn = Button::with_label("EN / RU");
    top.append(&lang_btn);
    root.append(&top);

    // Header
    let header = GtkBox::new(Orientation::Horizontal, 14);
    let logo = Image::from_icon_name("aetheros");
    logo.set_pixel_size(56);
    header.append(&logo);

    let h_text = GtkBox::new(Orientation::Vertical, 4);
    let title_lbl = Label::new(None);
    title_lbl.set_xalign(0.0);
    title_lbl.add_css_class("title");
    let sub_lbl = Label::new(None);
    sub_lbl.set_xalign(0.0);
    sub_lbl.add_css_class("subtitle");
    h_text.append(&title_lbl);
    h_text.append(&sub_lbl);
    header.append(&h_text);
    root.append(&header);

    // Install card (only in Live session)
    let install_widgets = if live {
        let install_card = GtkBox::new(Orientation::Horizontal, 12);
        install_card.add_css_class("card");

        let ic_text = GtkBox::new(Orientation::Vertical, 4);
        ic_text.set_hexpand(true);
        let inst_title = Label::new(None);
        inst_title.set_xalign(0.0);
        inst_title.add_css_class("card-title");
        let inst_desc = Label::new(None);
        inst_desc.set_xalign(0.0);
        inst_desc.set_wrap(true);
        inst_desc.add_css_class("card-desc");
        ic_text.append(&inst_title);
        ic_text.append(&inst_desc);
        install_card.append(&ic_text);

        let inst_btn = Button::new();
        inst_btn.add_css_class("accent");
        inst_btn.set_valign(Align::Center);
        inst_btn.connect_clicked(|_| spawn_installer());
        install_card.append(&inst_btn);
        root.append(&install_card);

        Some((inst_title, inst_desc, inst_btn))
    } else {
        None
    };

    // AetherHub card (if installed)
    let hub_widgets = if Path::new(AETHERHUB_BIN).exists() {
        let hub_card = GtkBox::new(Orientation::Horizontal, 12);
        hub_card.add_css_class("card");

        let hb_text = GtkBox::new(Orientation::Vertical, 4);
        hb_text.set_hexpand(true);
        let hub_title = Label::new(None);
        hub_title.set_xalign(0.0);
        hub_title.add_css_class("card-title");
        let hub_desc = Label::new(None);
        hub_desc.set_xalign(0.0);
        hub_desc.set_wrap(true);
        hub_desc.add_css_class("card-desc");
        hb_text.append(&hub_title);
        hb_text.append(&hub_desc);
        hub_card.append(&hb_text);

        let hub_btn = Button::new();
        hub_btn.set_valign(Align::Center);
        hub_btn.connect_clicked(|_| {
            let _ = Command::new(AETHERHUB_BIN).spawn();
        });
        hub_card.append(&hub_btn);
        root.append(&hub_card);

        Some((hub_title, hub_desc, hub_btn))
    } else {
        None
    };

    // Footer
    let footer = GtkBox::new(Orientation::Horizontal, 0);
    let f_spacer = GtkBox::new(Orientation::Horizontal, 0);
    f_spacer.set_hexpand(true);
    footer.append(&f_spacer);
    let close_btn = Button::new();
    {
        let win_c = win.clone();
        close_btn.connect_clicked(move |_| win_c.close());
    }
    footer.append(&close_btn);
    root.append(&footer);

    let apply_lang = {
        let badge_lbl = badge_lbl.clone();
        let title_lbl = title_lbl.clone();
        let sub_lbl = sub_lbl.clone();
        let close_btn = close_btn.clone();
        let install_widgets = install_widgets.clone();
        let hub_widgets = hub_widgets.clone();
        move |current_lang: Lang| {
            let t = texts_for(current_lang);
            badge_lbl.set_text(if live { t.live_badge } else { t.installed_badge });
            title_lbl.set_text(t.title);
            sub_lbl.set_text(t.subtitle);
            if let Some((ref it, ref id, ref ib)) = install_widgets {
                it.set_text(t.install_title);
                id.set_text(t.install_desc);
                ib.set_label(t.install_btn);
            }
            if let Some((ref ht, ref hd, ref hb)) = hub_widgets {
                ht.set_text(t.hub_title);
                hd.set_text(t.hub_desc);
                hb.set_label(t.hub_btn);
            }
            close_btn.set_label(t.close_btn);
        }
    };

    apply_lang(lang.get());

    {
        let lang_c = lang.clone();
        let apply_c = apply_lang.clone();
        lang_btn.connect_clicked(move |_| {
            let next = match lang_c.get() {
                Lang::En => Lang::Ru,
                Lang::Ru => Lang::En,
            };
            lang_c.set(next);
            apply_c(next);
        });
    }

    win.set_child(Some(&root));
    install_css();
    win.present();

    if !live {
        if let Some(done) = done_file_path() {
            if let Some(parent) = done.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let _ = fs::write(done, b"");
        }
    }
}

fn main() {
    let autostart = env::args().any(|a| a == "--autostart");
    if autostart && !is_live() {
        if let Some(done) = done_file_path() {
            if done.exists() {
                return;
            }
        }
    }

    let app = Application::builder()
        .application_id(APP_ID)
        .flags(ApplicationFlags::default())
        .build();
    app.connect_activate(build_ui);
    app.run_with_args(&[] as &[&str]);
}
