#[path = "../engine.rs"]
mod engine;

use engine::{InstallConfig, Mode};

fn usage() -> ! {
    eprintln!("Aether Installer engine");
    eprintln!("Clean:  aether-install-engine clean DISK USER HOST TIMEZONE DESKTOP LOCALE KEYBOARD 'ERASE /dev/sdX' [detect-os=yes|no]");
    eprintln!("Dual:   aether-install-engine dual ROOT EFI USER HOST TIMEZONE DESKTOP LOCALE KEYBOARD 'FORMAT /dev/sdXN' [detect-os=yes|no]");
    eprintln!("Manual: aether-install-engine manual ROOT EFI USER HOST TIMEZONE DESKTOP LOCALE KEYBOARD 'FORMAT /dev/sdXN' [detect-os=yes|no]");
    eprintln!("Pass '-' instead of EFI on a Legacy (BIOS) computer.");
    std::process::exit(2);
}

// A Legacy (BIOS) install has no EFI partition. The GUI passes '-' for it so
// the argument count stays the same.
fn efi_argument(value: &str) -> Option<String> {
    let value = value.trim();
    if value.is_empty() || value == "-" || value.eq_ignore_ascii_case("none") {
        None
    } else {
        Some(value.to_string())
    }
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();

    // The bootloader option is optional so existing command lines keep working.
    let detect_os = match args.last().map(String::as_str) {
        Some("detect-os=no") => {
            args.pop();
            false
        }
        Some("detect-os=yes") => {
            args.pop();
            true
        }
        _ => true,
    };

    let config = match args.first().map(String::as_str) {
        Some("clean") if args.len() == 9 => InstallConfig {
            mode: Mode::Clean,
            disk: args[1].clone(),
            root_partition: None,
            efi_partition: None,
            username: args[2].clone(),
            hostname: args[3].clone(),
            timezone: args[4].clone(),
            desktop: args[5].clone(),
            locale: args[6].clone(),
            keyboard: args[7].clone(),
            confirmation: args[8].clone(),
            detect_os,
        },
        Some("dual") if args.len() == 10 => InstallConfig {
            mode: Mode::DualBoot,
            disk: String::new(),
            root_partition: Some(args[1].clone()),
            efi_partition: efi_argument(&args[2]),
            username: args[3].clone(),
            hostname: args[4].clone(),
            timezone: args[5].clone(),
            desktop: args[6].clone(),
            locale: args[7].clone(),
            keyboard: args[8].clone(),
            confirmation: args[9].clone(),
            detect_os,
        },
        Some("manual") if args.len() == 10 => InstallConfig {
            mode: Mode::Manual,
            disk: String::new(),
            root_partition: Some(args[1].clone()),
            efi_partition: efi_argument(&args[2]),
            username: args[3].clone(),
            hostname: args[4].clone(),
            timezone: args[5].clone(),
            desktop: args[6].clone(),
            locale: args[7].clone(),
            keyboard: args[8].clone(),
            confirmation: args[9].clone(),
            detect_os,
        },
        _ => usage(),
    };

    match engine::execute(config) {
        Ok(()) => {
            println!("AetherOS installation completed.");
            println!("You can now reboot and remove the installation media.");
        }
        Err(error) => {
            eprintln!("Installation failed: {error}");
            std::process::exit(1);
        }
    }
}
