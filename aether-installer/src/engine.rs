use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

const TARGET: &str = "/mnt/aetheros-target";
const SUITE: &str = "trixie";

// The installer is shipped for amd64 and arm64 Live ISOs. Keep the Debian
// architecture and UEFI bootloader names in sync with the binary that is
// actually running instead of hard-coding x86_64.
fn debian_arch() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "arm64"
    } else {
        "amd64"
    }
}

fn kernel_package() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "linux-image-arm64"
    } else {
        "linux-image-amd64"
    }
}

fn grub_efi_package() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "grub-efi-arm64"
    } else {
        "grub-efi-amd64"
    }
}

fn grub_efi_target() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "arm64-efi"
    } else {
        "x86_64-efi"
    }
}

// Secure Boot only accepts a loader signed with the Microsoft key. The plain
// grubx64.efi that grub-efi-amd64 ships is unsigned: firmware with Secure Boot
// enabled refuses it and the machine stops at "No Bootable Device". shim does
// the signing job and then starts the signed grub.
fn grub_signed_packages() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "shim-signed grub-efi-arm64-signed"
    } else {
        "shim-signed grub-efi-amd64-signed"
    }
}

fn shim_efi_name() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "shimaa64.efi"
    } else {
        "shimx64.efi"
    }
}

fn mok_efi_name() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "mmaa64.efi"
    } else {
        "mmx64.efi"
    }
}

fn grub_efi_binary() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "grubaa64.efi"
    } else {
        "grubx64.efi"
    }
}

fn fallback_efi_name() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "BOOTAA64.EFI"
    } else {
        "BOOTX64.EFI"
    }
}

// Legacy (BIOS/CSM) boot writes the grub core image to the disk boot sector and
// loads it from the i386-pc modules. Debian ships this path on amd64 only.
fn grub_bios_package() -> &'static str {
    "grub-pc"
}

fn grub_bios_target() -> &'static str {
    "i386-pc"
}

fn bios_boot_supported() -> bool {
    cfg!(target_arch = "x86_64")
}

// GPT reserves no space in front of the first partition, so grub needs its own
// 1 MiB BIOS boot partition with this type GUID.
fn bios_boot_partition_guid() -> &'static str {
    "21686148-6449-6E6F-744E-656564454649"
}

/// The firmware decides which bootloader the installer must write. EFI
/// variables exist only when the machine booted the live media in UEFI mode.
fn firmware_is_uefi() -> bool {
    Path::new("/sys/firmware/efi").exists()
}

static CANCEL_REQUESTED: AtomicBool = AtomicBool::new(false);

extern "C" fn handle_cancel_signal(_: i32) {
    CANCEL_REQUESTED.store(true, Ordering::Relaxed);
}

fn install_cancel_handlers() {
    unsafe {
        // Linux signal numbers: SIGINT=2, SIGTERM=15. The handler only flips
        // an atomic flag; normal Rust control flow performs MountGuard cleanup.
        signal(2, Some(handle_cancel_signal));
        signal(15, Some(handle_cancel_signal));
    }
}

fn cancellation_requested() -> bool {
    CANCEL_REQUESTED.load(Ordering::Relaxed)
}

// Machine-readable operation updates consumed by the GTK installer. These are
// stage labels, not percentages: long-running commands remain indeterminate.
fn report_progress(stage: &str) {
    println!("AETHER_PROGRESS:{stage}");
    let _ = io::stdout().flush();
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Clean,
    DualBoot,
    Manual,
}

#[derive(Debug, Clone)]
pub struct InstallConfig {
    pub mode: Mode,
    pub disk: String,
    pub root_partition: Option<String>,
    pub efi_partition: Option<String>,
    pub username: String,
    pub hostname: String,
    pub timezone: String,
    pub desktop: String,
    pub locale: String,
    pub keyboard: String,
    pub confirmation: String,
    /// Add other installed operating systems to the GRUB menu (os-prober).
    pub detect_os: bool,
}

fn run(program: &str, args: &[&str]) -> Result<(), String> {
    if cancellation_requested() {
        return Err("Installation cancelled by the user.".into());
    }
    let status = Command::new(program)
        .args(args)
        .status()
        .map_err(|e| format!("Could not start {program}: {e}"))?;
    if cancellation_requested() {
        Err("Installation cancelled by the user.".into())
    } else if status.success() {
        Ok(())
    } else {
        Err(format!("{program} exited with status {status}"))
    }
}

fn output(program: &str, args: &[&str]) -> Result<String, String> {
    if cancellation_requested() {
        return Err("Installation cancelled by the user.".into());
    }
    let result = Command::new(program)
        .args(args)
        .output()
        .map_err(|e| format!("Could not start {program}: {e}"))?;
    if cancellation_requested() {
        return Err("Installation cancelled by the user.".into());
    }
    if !result.status.success() {
        return Err(format!("{program} failed: {}", String::from_utf8_lossy(&result.stderr)));
    }
    Ok(String::from_utf8_lossy(&result.stdout).trim().to_string())
}

fn safe_device(value: &str) -> bool {
    value.starts_with("/dev/")
        && value.len() > 5
        && value.chars().all(|c| c.is_ascii_alphanumeric() || c == '/' || c == '_' || c == '-' || c == '.')
        && !value.contains("..")
}

fn supported_locale(locale: &str) -> bool {
    if locale.is_empty()
        || locale.contains("..")
        || !locale.chars().all(|c| c.is_ascii_alphanumeric() || "_-.@".contains(c))
    {
        return false;
    }
    if locale == "C.UTF-8" {
        return true;
    }
    fs::read_to_string("/usr/share/i18n/SUPPORTED")
        .map(|supported| {
            supported.lines().any(|line| {
                line.split_whitespace().next() == Some(locale)
                    && line.split_whitespace().nth(1).map(|encoding| encoding.eq_ignore_ascii_case("UTF-8")).unwrap_or(false)
            })
        })
        .unwrap_or(false)
}

fn supported_keyboard_layout(layout: &str) -> bool {
    if layout.is_empty()
        || !layout.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return false;
    }
    for path in ["/usr/share/X11/xkb/rules/base.lst", "/usr/share/X11/xkb/rules/evdev.lst"] {
        let Ok(contents) = fs::read_to_string(path) else { continue; };
        let mut in_layout_section = false;
        for line in contents.lines() {
            let line = line.trim();
            if line.starts_with("! ") {
                in_layout_section = line == "! layout";
                continue;
            }
            if in_layout_section {
                if let Some(candidate) = line.split_whitespace().next() {
                    if candidate == layout {
                        return true;
                    }
                }
            }
        }
    }
    false
}

fn validate_identity(config: &InstallConfig) -> Result<(), String> {
    let user_ok = !config.username.is_empty()
        && config.username.len() <= 32
        && config.username.as_bytes()[0].is_ascii_lowercase()
        && config.username.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-');
    if !user_ok {
        return Err("Username must start with a lowercase letter and contain only lowercase letters, digits, _ or -.".into());
    }

    let host_ok = !config.hostname.is_empty()
        && config.hostname.len() <= 63
        && config.hostname.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        && config.hostname.as_bytes()[0].is_ascii_alphanumeric()
        && config.hostname.as_bytes()[config.hostname.len() - 1].is_ascii_alphanumeric();
    if !host_ok {
        return Err("Hostname must contain lowercase letters, digits and hyphens.".into());
    }

    if !SUPPORTED_DESKTOPS.contains(&config.desktop.as_str()) {
        return Err("Unsupported desktop selection.".into());
    }
    if !supported_locale(&config.locale) {
        return Err("Unsupported locale selection. Choose a UTF-8 locale available in /usr/share/i18n/SUPPORTED.".into());
    }
    if !supported_keyboard_layout(&config.keyboard) {
        return Err("Unsupported keyboard layout. Choose a layout listed in the system XKB rules.".into());
    }
    if config.timezone.is_empty() || config.timezone.contains("..") || !config.timezone.chars().all(|c| c.is_ascii_alphanumeric() || c == '/' || c == '_' || c == '-' || c == '+') || !Path::new("/usr/share/zoneinfo").join(&config.timezone).is_file() {
        return Err("Selected time zone does not exist in /usr/share/zoneinfo.".into());
    }
    Ok(())
}

fn require_root() -> Result<(), String> {
    if libc_getuid() != 0 {
        return Err("The installation engine must be run as root through the system authorization dialog.".into());
    }
    Ok(())
}

// Kept as a tiny FFI call so the engine does not need another Rust dependency.
extern "C" {
    fn getuid() -> u32;
    fn signal(
        signal: i32,
        handler: Option<extern "C" fn(i32)>,
    ) -> Option<extern "C" fn(i32)>;
}
fn libc_getuid() -> u32 {
    unsafe { getuid() }
}

fn is_partition(device: &str) -> Result<bool, String> {
    if !safe_device(device) {
        return Ok(false);
    }
    Ok(output("lsblk", &["-dn", "-o", "TYPE", device])? == "part")
}

fn ensure_unmounted(device: &str) -> Result<(), String> {
    let mounts = output("lsblk", &["-nrpo", "MOUNTPOINT", device])?;
    if mounts.lines().any(|line| !line.trim().is_empty()) {
        return Err(format!("{device} has mounted filesystems. Close applications using it and unmount it before continuing."));
    }
    Ok(())
}

fn child_partitions(disk: &str) -> Result<Vec<String>, String> {
    let text = output("lsblk", &["-lnpo", "NAME,TYPE", disk])?;
    let mut result = Vec::new();
    for line in text.lines().skip(1) {
        let mut fields = line.split_whitespace();
        let name = fields.next().unwrap_or("");
        let kind = fields.next().unwrap_or("");
        if kind == "part" {
            result.push(name.to_string());
        }
    }
    Ok(result)
}

/// Target layout: the root partition, the EFI System Partition (UEFI only) and
/// the disk that receives the bootloader (Legacy BIOS only).
struct Layout {
    root: String,
    efi: Option<String>,
    disk: String,
}

fn prepare_clean_disk(disk: &str, confirmation: &str, uefi: bool) -> Result<Layout, String> {
    if !safe_device(disk) {
        return Err("Invalid disk path.".into());
    }
    if disk.trim_start_matches("/dev/").starts_with("zram") {
        return Err("The selected target cannot be a ZRAM (in-memory) block device.".into());
    }
    if confirmation != format!("ERASE {disk}") {
        return Err(format!("Confirmation did not match. Type exactly: ERASE {disk}"));
    }
    if output("lsblk", &["-dn", "-o", "TYPE", disk])? != "disk" {
        return Err("The selected target must be a whole disk, not a partition.".into());
    }
    ensure_unmounted(disk)?;
    let bytes = output("lsblk", &["-bnd", "-o", "SIZE", disk])?.parse::<u64>().unwrap_or(0);
    if bytes < 16 * 1024 * 1024 * 1024 {
        return Err("The selected disk is smaller than the 16 GiB minimum.".into());
    }

    eprintln!("WARNING: partition table and all data on {disk} will be erased.");
    // Old labels left on the disk make grub see more than one partition table.
    // It then refuses to embed its core image ("Embedding is not possible").
    // Remove every signature and zero the first and last 2 MiB before the new
    // GPT label is written.
    if let Ok(old) = child_partitions(disk) {
        for part in old {
            let _ = Command::new("wipefs").args(["-a", "-f", &part]).status();
        }
    }
    let _ = Command::new("wipefs").args(["-a", "-f", disk]).status();
    let zero = format!("of={disk}");
    run("dd", &["if=/dev/zero", &zero, "bs=1M", "count=2", "conv=fsync"])?;
    let size_mib = bytes / (1024 * 1024);
    if size_mib > 4 {
        let seek = format!("seek={}", size_mib - 2);
        run("dd", &["if=/dev/zero", &zero, "bs=1M", &seek, "count=2", "conv=fsync"])?;
    }
    run("parted", &["-s", disk, "mklabel", "gpt"])?;
    if uefi {
        run("parted", &["-s", disk, "mkpart", "ESP", "fat32", "1MiB", "513MiB"])?;
        run("parted", &["-s", disk, "set", "1", "esp", "on"])?;
        run("parted", &["-s", disk, "mkpart", "AetherOS", "ext4", "513MiB", "100%"])?;
    } else {
        // Legacy boot keeps the whole root partition. Reserve the first 1 MiB
        // for the grub core image instead of shrinking the root partition.
        run("parted", &["-s", disk, "mkpart", "primary", "1MiB", "2MiB"])?;
        run("parted", &["-s", disk, "set", "1", "bios_grub", "on"])?;
        run("parted", &["-s", disk, "mkpart", "AetherOS", "ext4", "2MiB", "100%"])?;
    }
    let mut partitions = Vec::new();
    for _ in 0..10 {
        run("partprobe", &[disk])?;
        run("udevadm", &["settle"])?;
        partitions = child_partitions(disk)?;
        if partitions.len() >= 2 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    if partitions.len() < 2 {
        return Err("Partitioning did not create the expected boot and root partitions.".into());
    }
    if !uefi {
        // Without the bios_grub type GUID grub cannot embed its core image on GPT.
        let types = output("lsblk", &["-lnpo", "PARTTYPE", disk])?.to_ascii_uppercase();
        if !types.contains(&bios_boot_partition_guid().to_ascii_uppercase()) {
            return Err(format!(
                "Partitioning did not create the BIOS boot partition on {disk}. The Legacy bootloader cannot be installed."
            ));
        }
    }
    Ok(Layout {
        efi: if uefi { Some(partitions[0].clone()) } else { None },
        root: partitions[1].clone(),
        disk: disk.to_string(),
    })
}

fn prepare_existing_partitions(
    root: &str,
    efi: Option<&str>,
    confirmation: &str,
    uefi: bool,
) -> Result<Layout, String> {
    if !safe_device(root) || !is_partition(root)? {
        return Err("The root target must be an existing partition.".into());
    }
    if confirmation != format!("FORMAT {root}") {
        return Err(format!("Confirmation did not match. Type exactly: FORMAT {root}"));
    }
    let disk_name = output("lsblk", &["-dn", "-o", "PKNAME", root])?;
    if disk_name.is_empty() {
        return Err("Cannot find the disk that holds the selected root partition.".into());
    }
    let disk = format!("/dev/{disk_name}");

    let efi = if uefi {
        let efi = efi.ok_or("An existing EFI System Partition is required on a UEFI computer.")?;
        if !safe_device(efi) || efi == root || !is_partition(efi)? {
            return Err("Select a different valid EFI partition path.".into());
        }
        ensure_unmounted(efi)?;
        let efi_fs = output("lsblk", &["-dn", "-o", "FSTYPE", efi])?.to_ascii_lowercase();
        if efi_fs != "vfat" {
            return Err("The selected EFI partition is not identified as an EFI System Partition (FAT32).".into());
        }
        let efi_parent = output("lsblk", &["-dn", "-o", "PKNAME", efi])?;
        if efi_parent != disk_name {
            return Err("The root and EFI partitions must belong to the same physical disk.".into());
        }
        Some(efi.to_string())
    } else {
        // Legacy boot has no EFI partition. On GPT the grub core image needs a
        // BIOS boot partition, so refuse a layout that cannot hold it.
        let table = output("lsblk", &["-dn", "-o", "PTTYPE", &disk])?.to_ascii_lowercase();
        if table == "gpt" {
            let types = output("lsblk", &["-lnpo", "PARTTYPE", &disk])?.to_ascii_uppercase();
            if !types.contains(&bios_boot_partition_guid().to_ascii_uppercase()) {
                return Err(format!(
                    "{disk} uses a GPT partition table without a BIOS boot partition. Create a 1 MiB unformatted partition with the bios_grub flag, or use a disk with an MS-DOS partition table."
                ));
            }
        }
        None
    };

    ensure_unmounted(root)?;
    let root_fs = output("lsblk", &["-dn", "-o", "FSTYPE", root])?.to_ascii_lowercase();
    if ["ntfs", "vfat", "fat", "exfat", "swap"].contains(&root_fs.as_str()) {
        return Err("The selected root partition has a Windows, EFI, or swap filesystem. Choose a dedicated Linux root partition.".into());
    }

    // Reformat only the explicitly confirmed Linux root partition; the EFI partition is preserved.
    Ok(Layout {
        efi,
        root: root.to_string(),
        disk,
    })
}

fn write_file(path: &Path, contents: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(path, contents).map_err(|e| format!("Could not write {}: {e}", path.display()))
}

/// Many firmwares (Acer laptops, for example) ignore the removable-media
/// fallback path and only start an entry stored in NVRAM. grub-install can
/// return success inside the chroot without writing that entry, because the
/// EFI variables are not always writable there. Check the firmware list and
/// add the missing "AetherOS" entry here.
fn ensure_efi_boot_entry(efi: &str) {
    if !Path::new("/sys/firmware/efi/efivars").exists() {
        eprintln!("warning: EFI variables are not available; skipping the boot entry check.");
        return;
    }
    let entries = match output("efibootmgr", &[]) {
        Ok(entries) => entries,
        Err(error) => {
            eprintln!("warning: cannot read the EFI boot entries: {error}");
            return;
        }
    };
    if entries
        .lines()
        .any(|line| line.split_whitespace().nth(1) == Some("AetherOS"))
    {
        return;
    }
    let disk = match output("lsblk", &["-dn", "-o", "PKNAME", efi]) {
        Ok(disk) if !disk.is_empty() => disk,
        _ => {
            eprintln!("warning: cannot find the disk of {efi}; skipping the boot entry.");
            return;
        }
    };
    let part = match output("lsblk", &["-dn", "-o", "PARTN", efi]) {
        Ok(part) if !part.is_empty() => part,
        _ => {
            eprintln!("warning: cannot find the partition number of {efi}; skipping the boot entry.");
            return;
        }
    };
    let loader_dir = Path::new(TARGET).join("boot/efi/EFI/AetherOS");
    let mut loaders = Vec::new();
    for name in [shim_efi_name(), grub_efi_binary()] {
        if loader_dir.join(name).is_file() {
            loaders.push(format!("\\EFI\\AetherOS\\{name}"));
        }
    }
    if loaders.is_empty() {
        eprintln!("warning: the EFI partition holds no AetherOS loader; the system may not boot.");
        return;
    }
    for loader in loaders {
        let status = Command::new("efibootmgr")
            .arg("-c")
            .arg("-d")
            .arg(&disk)
            .arg("-p")
            .arg(&part)
            .arg("-L")
            .arg("AetherOS")
            .arg("-l")
            .arg(&loader)
            .status();
        if matches!(status, Ok(status) if status.success()) {
            println!("Added the AetherOS UEFI boot entry ({loader}).");
            return;
        }
    }
    eprintln!(
        "warning: could not add the AetherOS UEFI boot entry. Choose it in the firmware boot menu."
    );
}

fn chroot(target: &str, script: &str) -> Result<(), String> {
    let script_path = Path::new(target).join("tmp/aetheros-configure.sh");
    write_file(&script_path, script)?;
    run("chmod", &["0700", script_path.to_str().unwrap_or("")])?;
    run("chroot", &[target, "/bin/bash", "/tmp/aetheros-configure.sh"])?;
    fs::remove_file(script_path).ok();
    Ok(())
}

struct MountGuard;
impl Drop for MountGuard {
    fn drop(&mut self) {
        for mount in ["run", "sys", "proc", "dev", "boot/efi", ""] {
            let path = if mount.is_empty() { TARGET.to_string() } else { format!("{TARGET}/{mount}") };
            // Legacy installs have no /boot/efi; skip paths that do not exist.
            if !Path::new(&path).exists() {
                continue;
            }
            let _ = Command::new("umount").args(["-R", &path]).status();
        }
    }
}

// AetherOS 2.1.0 desktop editions. The names are the canonical values that the
// CLI, the GUI and the desktop manifests in /etc/aetheros/desktops use.
const SUPPORTED_DESKTOPS: [&str; 9] = [
    "XFCE",
    "GNOME",
    "i3",
    "ICEWM",
    "MATE",
    "CINNAMON",
    "LXQT",
    "OPENBOX",
    "FLUXBOX",
];

// The live ISO ships a package manifest for every desktop in
// /etc/aetheros/desktops/<name>.txt, so an online install puts the desktop that
// the user selected in the installer on the target disk. Older ISOs only carry
// the manifest of their own edition; fall back to it.
fn desktop_manifest(desktop: &str) -> String {
    let per_desktop = format!("/etc/aetheros/desktops/{}.txt", desktop.to_ascii_lowercase());
    if Path::new(&per_desktop).is_file() {
        per_desktop
    } else {
        "/etc/aetheros/desktop-packages.txt".to_string()
    }
}

fn check_offline_source(desktop: &str) -> Result<(), String> {
    let executable = match desktop {
        "XFCE" => "/usr/bin/xfce4-session",
        "GNOME" => "/usr/bin/gnome-session",
        "i3" => "/usr/bin/i3",
        "ICEWM" => "/usr/bin/icewm-session",
        "MATE" => "/usr/bin/mate-session",
        "CINNAMON" => "/usr/bin/cinnamon-session",
        "LXQT" => "/usr/bin/startlxqt",
        "OPENBOX" => "/usr/bin/openbox-session",
        "FLUXBOX" => "/usr/bin/startfluxbox",
        _ => return Err("Unsupported desktop environment.".into()),
    };
    if !Path::new(executable).is_file() {
        return Err(format!(
            "No internet connection and this live ISO does not contain {desktop}. Build or boot an ISO with that desktop, or connect to the internet. No disk changes were made."
        ));
    }
    for required in ["/usr/sbin/grub-install", "/usr/sbin/update-grub", "/usr/sbin/update-initramfs"] {
        if !Path::new(required).exists() {
            return Err(format!("Offline installation is missing required tool {required}. No disk changes were made."));
        }
    }
    Ok(())
}

fn copy_live_asset(source: &str) -> Result<(), String> {
    let source_path = Path::new(source);
    if !source_path.exists() {
        return Ok(());
    }
    let parent = source_path.parent().ok_or("Invalid AetherOS asset path")?;
    let relative_parent = parent.strip_prefix("/").map_err(|e| e.to_string())?;
    let destination = Path::new(TARGET).join(relative_parent);
    fs::create_dir_all(&destination).map_err(|e| e.to_string())?;
    run("rsync", &["-aAXH", source, destination.to_str().unwrap_or("")])
}

fn install_aetheros_assets() -> Result<(), String> {
    for source in [
        "/etc/aetheros",
        "/etc/xdg",
        "/etc/skel",
        "/etc/dconf",
        "/etc/gtk-3.0",
        "/etc/gtk-4.0",
        "/etc/gdm3",
        "/etc/lightdm",
        "/etc/sudoers.d",
        "/etc/default/grub",
        "/etc/os-release",
        "/usr/lib/os-release",
        "/usr/share/aetheros",
        "/usr/share/backgrounds",
        // AetherM3 (Material 3) themes for the desktop editions.
        "/usr/share/themes/AetherM3",
        "/usr/share/icewm/themes/AetherM3",
        "/usr/share/fluxbox/styles/AetherM3",
        "/usr/share/lxqt/palettes/AetherM3",
        "/usr/share/pixmaps",
        "/usr/share/icons/hicolor",
        "/usr/share/plymouth",
        "/usr/share/glib-2.0/schemas",
        "/usr/local/bin/aetherhub",
        "/usr/local/bin/aetherstore",
        "/usr/local/bin/aetheros-firstboot",
        "/usr/local/bin/aetheros-wallpaper",
        "/usr/local/bin/aetheros-welcome",
        "/usr/local/bin/aetheros-update",
        "/usr/local/sbin/aetherstore-ctl",
        "/usr/local/sbin/aetheros-firstboot-ctl",
        "/usr/local/sbin/aetheros-network-ctl",
        "/usr/local/sbin/aetheros-tune",
        "/usr/local/sbin/aetheros-netinstall",
        "/usr/local/sbin/aetheros-postinstall",
        "/usr/share/applications/aetherhub.desktop",
        "/usr/share/applications/aetherstore.desktop",
        "/usr/share/applications/aetheros-welcome.desktop",
        "/usr/share/applications/aetheros-firstboot.desktop",
        "/usr/share/icons/hicolor/scalable/apps/aetherstore.svg",
    ] {
        copy_live_asset(source)?;
    }
    Ok(())
}

fn install_system(config: &InstallConfig, layout: &Layout, online: bool) -> Result<(), String> {
    let _mount_guard = MountGuard;
    report_progress("Formatting target partitions");
    if config.mode == Mode::Clean {
        if let Some(efi) = layout.efi.as_deref() {
            run("mkfs.fat", &["-F", "32", efi])?;
        }
    }
    run("mkfs.ext4", &["-F", &layout.root])?;
    let root_path = PathBuf::from(TARGET);
    fs::create_dir_all(&root_path).map_err(|e| e.to_string())?;
    run("mount", &[&layout.root, TARGET])?;
    if let Some(efi) = layout.efi.as_deref() {
        fs::create_dir_all(root_path.join("boot/efi")).map_err(|e| e.to_string())?;
        run("mount", &[efi, root_path.join("boot/efi").to_str().unwrap_or("")])?;
    }

    if online {
        report_progress("Installing the Debian base system");
        // Install the locale tools with the base system so locale-gen exists even before the
        // package stage runs inside the chroot.
        run("debootstrap", &["--arch", debian_arch(), "--components=main,contrib,non-free-firmware", "--include=locales", SUITE, TARGET, "https://deb.debian.org/debian"])?;
    } else {
        report_progress("Copying the live AetherOS system");
        // The live ISO already contains a complete, bootable AetherOS userspace. Reuse it
        // offline, while excluding runtime mounts and temporary live-session state.
        run("rsync", &[
            "-aAXH", "--numeric-ids", "--delete",
            "--exclude=/dev/***", "--exclude=/proc/***", "--exclude=/sys/***",
            "--exclude=/run/***", "--exclude=/tmp/***", "--exclude=/mnt/***",
            "--exclude=/media/***", "--exclude=/boot/efi/***",
            "--exclude=/run/live/***", "--exclude=/lib/live/mount/***",
            "/", "/mnt/aetheros-target/",
        ])?;
    }

    if online {
        report_progress("Applying AetherOS system assets");
        install_aetheros_assets()?;
    }

    report_progress("Preparing installed-system configuration");
    for source in ["/dev", "/proc", "/sys"] {
        let directory = root_path.join(source.trim_start_matches('/'));
        fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
        run("mount", &["--rbind", source, directory.to_str().unwrap_or("")])?;
        run("mount", &["--make-rslave", directory.to_str().unwrap_or("")])?;
    }
    // Give the chroot its own empty /run instead of binding the live session's
    // /run. The live /run carries systemd and dbus state plus service lock files
    // such as /run/adduser, and package post-installation scripts (lightdm,
    // rtkit, colord, avahi) then fail with "could not open lock file
    // /run/adduser" or try to talk to the live systemd. This is what made the
    // desktop package stage abort with "dpkg returned an error code (1)".
    let run_directory = root_path.join("run");
    fs::create_dir_all(&run_directory).map_err(|e| e.to_string())?;
    run("mount", &["-t", "tmpfs", "-o", "mode=0755", "tmpfs", run_directory.to_str().unwrap_or("")])?;
    fs::create_dir_all(run_directory.join("lock")).map_err(|e| e.to_string())?;

    let uuid_root = output("blkid", &["-s", "UUID", "-o", "value", &layout.root])?;
    let mut fstab = format!("UUID={uuid_root} / ext4 defaults,noatime 0 1\n");
    if let Some(efi) = layout.efi.as_deref() {
        let uuid_efi = output("blkid", &["-s", "UUID", "-o", "value", efi])?;
        fstab.push_str(&format!("UUID={uuid_efi} /boot/efi vfat umask=0077 0 1\n"));
    }
    write_file(&root_path.join("etc/fstab"), &fstab)?;

    if online {
        // apt and dpkg must never stop at a conffile question in the chroot.
        // The live system ships AetherOS-branded files that some packages also
        // ship (/etc/skel/.face, the xfce4 xsettings.xml channel and
        // /etc/lightdm/lightdm-gtk-greeter.conf). Without this policy dpkg asks
        // "Configuration file ...", reads EOF from stdin and aborts with "end of
        // file on stdin at conffile prompt". That left desktop-base,
        // lightdm-gtk-greeter and xfce4-settings unconfigured.
        let apt_conf = root_path.join("etc/apt/apt.conf.d");
        fs::create_dir_all(&apt_conf).map_err(|e| e.to_string())?;
        write_file(&apt_conf.join("90aetheros-conffiles"), "Dpkg::Options {\n  \"--force-confdef\";\n  \"--force-confold\";\n};\n")?;
    }

    let script = format!(r#"#!/bin/bash
set -euo pipefail
# The installer GUI gives this script no usable stdin. A package that asks a
# question would get EOF and fail, so make such a question fail early instead.
exec </dev/null
export DEBIAN_FRONTEND=noninteractive
echo '{hostname}' > /etc/hostname
cat > /etc/hosts <<'EOF'
127.0.0.1 localhost
127.0.1.1 {hostname}
::1 localhost ip6-localhost ip6-loopback
EOF
ln -sf /usr/share/zoneinfo/{timezone} /etc/localtime
# Install packages first: locales and the rest of the base system come from this stage.
# In offline mode it is a comment, and the live ISO already ships these packages.
{package_stage}
if command -v locale-gen >/dev/null 2>&1; then
  if [ -f /etc/locale.gen ] && ! grep -qxF '{locale} UTF-8' /etc/locale.gen; then
    echo '{locale} UTF-8' >> /etc/locale.gen
  fi
  locale-gen
  update-locale LANG={locale} || echo 'Could not set LANG; keeping the system default locale.' >&2
else
  echo 'The locales package is missing; skipping locale generation.' >&2
fi
echo 'XKBMODEL="pc105"' > /etc/default/keyboard
echo 'XKBLAYOUT="{keyboard}"' >> /etc/default/keyboard
echo 'XKBVARIANT=""' >> /etc/default/keyboard
echo 'XKBOPTIONS=""' >> /etc/default/keyboard
if ! id -u {username} >/dev/null 2>&1; then
  useradd -m -s /bin/bash -G sudo {username}
else
  usermod -aG sudo {username}
fi
if [ "{username}" != "aetheros" ] && id -u aetheros >/dev/null 2>&1; then
  usermod -L aetheros
fi
if [ -f /etc/lightdm/lightdm.conf ]; then
  sed -i '/^[[:space:]]*autologin-user[[:space:]]*=/d' /etc/lightdm/lightdm.conf
fi
"#,
        hostname=config.hostname,
        timezone=config.timezone,
        locale=config.locale,
        keyboard=config.keyboard,
        username=config.username,
        package_stage=if online {
            format!(r#"apt-get update
# Never start services while packages configure: the chroot has its own /run,
# so invoke-rc.d and deb-systemd-invoke stay inside the installed system.
printf '#!/bin/sh\nexit 101\n' > /usr/sbin/policy-rc.d
chmod 0755 /usr/sbin/policy-rc.d
# Keep debconf and perl quiet; the target locale is generated after this stage.
export LC_ALL=C.UTF-8
export LANG=C.UTF-8
# The installer wrote /etc/apt/apt.conf.d/90aetheros-conffiles. That policy
# makes apt and dpkg keep the files already on disk and never ask about them.
apt-get install -y {kernel} {grub} systemd-sysv systemd sudo network-manager locales keyboard-configuration os-prober
if [ -f /etc/aetheros/packages-base.txt ]; then
  if ! xargs -r apt-get install -y < /etc/aetheros/packages-base.txt; then
    echo 'Retrying the configuration of the base packages...' >&2
    dpkg --force-confdef --force-confold --configure -a >&2 || true
  fi
  if dpkg --audit | grep -q .; then
    echo 'AetherOS base packages failed to install. Unconfigured packages:' >&2
    dpkg --audit >&2 || true
    exit 1
  fi
else
  echo 'AetherOS package manifest is missing from the live ISO.' >&2
  exit 1
fi
if [ -f {desktop_manifest} ]; then
  if ! xargs -r apt-get install -y < {desktop_manifest}; then
    echo 'Retrying the configuration of the desktop packages...' >&2
    dpkg --force-confdef --force-confold --configure -a >&2 || true
  fi
  if dpkg --audit | grep -q .; then
    echo 'AetherOS desktop packages failed to install. Unconfigured packages:' >&2
    dpkg --audit >&2 || true
    exit 1
  fi
else
  echo 'AetherOS desktop package manifest is missing from the live ISO.' >&2
  exit 1
fi
rm -f /usr/sbin/policy-rc.d
rm -f /etc/apt/apt.conf.d/90aetheros-conffiles"#, kernel=kernel_package(), grub=if layout.efi.is_some() { grub_efi_package() } else { grub_bios_package() }, desktop_manifest=desktop_manifest(&config.desktop))
        } else {
            String::from("# Offline mode: reuse the packages already present in the live ISO.")
        },
    );
    report_progress("Configuring locale, desktop and user account");
    chroot(TARGET, &script)?;

    // Read the password from stdin so it never appears in process arguments or logs.
    report_progress("Setting the user account password");
    eprint!("Set a password for {}: ", config.username);
    io::stderr().flush().map_err(|e| e.to_string())?;
    let mut password_input = String::new();
    io::stdin().read_line(&mut password_input).map_err(|e| e.to_string())?;
    let password = password_input.trim_end_matches(|c| c == '\r' || c == '\n').to_string();
    if password.is_empty() || password.contains(':') || password.contains('\n') || password.contains('\r') {
        return Err("Password must not be empty or contain a colon.".into());
    }
    let mut child = Command::new("chroot")
        .args([TARGET, "chpasswd"])
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Could not set account password: {e}"))?;
    child.stdin.take().ok_or("Could not open password input")?
        .write_all(format!("{}:{}\n", config.username, password).as_bytes())
        .map_err(|e| e.to_string())?;
    if !child.wait().map_err(|e| e.to_string())?.success() {
        return Err("Could not set the new user's password.".into());
    }
    password_input.clear();

    let bootloader_stage = if layout.efi.is_some() {
        format!(r###"# Install the signed loader first. shim carries the Microsoft signature, so a
# machine with Secure Boot enabled starts it; the plain grub is unsigned.
apt-get install -y --no-install-recommends {signed_packages} >/dev/null 2>&1 || true
if grub-install --target={grub_target} --efi-directory=/boot/efi --bootloader-id=AetherOS --recheck --uefi-secure-boot; then
  echo 'Installed the signed UEFI bootloader (shim).'
else
  echo 'The signed bootloader is not available; installing the plain UEFI bootloader.' >&2
  grub-install --target={grub_target} --efi-directory=/boot/efi --bootloader-id=AetherOS --recheck
fi
esp=/boot/efi
loader_dir=$esp/EFI/AetherOS
fallback_dir=$esp/EFI/BOOT
if [ ! -f "$loader_dir/{grub_binary}" ]; then
  echo 'The installer did not write a UEFI loader to the EFI partition.' >&2
  exit 1
fi
# Firmware that ignores the NVRAM entry only looks at the removable-media path.
# Put a loader there too, so the disk stays bootable without a boot entry.
mkdir -p "$fallback_dir"
if [ -f "$loader_dir/{shim_name}" ]; then
  cp -f "$loader_dir/{shim_name}" "$fallback_dir/{fallback_name}"
  if [ -f "$loader_dir/{mok_name}" ]; then
    cp -f "$loader_dir/{mok_name}" "$fallback_dir/{mok_name}"
  fi
else
  cp -f "$loader_dir/{grub_binary}" "$fallback_dir/{fallback_name}"
fi
cp -f "$loader_dir/{grub_binary}" "$fallback_dir/{grub_binary}"
# grub started from EFI/BOOT reads its config from that directory, so point it
# at the real config on the root partition.
cat > "$fallback_dir/grub.cfg" <<'EOF'
search --no-floppy --set=root --fs-uuid {uuid_root}
configfile /boot/grub/grub.cfg
EOF
"###,
            grub_target = grub_efi_target(),
            signed_packages = grub_signed_packages(),
            grub_binary = grub_efi_binary(),
            shim_name = shim_efi_name(),
            mok_name = mok_efi_name(),
            fallback_name = fallback_efi_name(),
            uuid_root = uuid_root,
        )
    } else {
        // Legacy BIOS boot writes the grub core image to the disk boot sector.
        // The debconf answer keeps grub-pc from asking for a disk.
        format!(r###"printf 'grub-pc grub-pc/install_devices multiselect {disk}\n' | debconf-set-selections || true
if ! grub-install --target={bios_target} --recheck --no-floppy {disk}; then
  echo 'The BIOS bootloader could not be installed on {disk}.' >&2
  exit 1
fi
echo 'Installed the BIOS bootloader on {disk}.'
"###,
            disk = layout.disk,
            bios_target = grub_bios_target(),
        )
    };
    let os_prober_stage = if config.detect_os {
        String::from("if command -v os-prober >/dev/null 2>&1; then\n  if ! grep -q '^GRUB_DISABLE_OS_PROBER=false$' /etc/default/grub; then\n    echo 'GRUB_DISABLE_OS_PROBER=false' >> /etc/default/grub\n  fi\n  os-prober || true\nfi")
    } else {
        String::from("if ! grep -q '^GRUB_DISABLE_OS_PROBER=true$' /etc/default/grub; then\n  echo 'GRUB_DISABLE_OS_PROBER=true' >> /etc/default/grub\nfi")
    };
    let post = format!(r###"#!/bin/bash
set -euo pipefail
# The chroot inherits the live session LANG, but the target locale files are
# not ready here. LC_ALL=C keeps grub and perl from printing locale warnings.
export LC_ALL=C
export LANG=C
update-initramfs -u -k all
{bootloader}
{os_prober}
update-grub
systemctl enable NetworkManager
if [ -f /etc/sudoers.d/aetherhub ]; then
  chmod 0440 /etc/sudoers.d/aetherhub
  visudo -cf /etc/sudoers.d/aetherhub
fi
"###,
        bootloader = bootloader_stage,
        os_prober = os_prober_stage,
    );
    report_progress(if layout.efi.is_some() {
        "Installing the UEFI bootloader"
    } else {
        "Installing the Legacy BIOS bootloader"
    });
    chroot(TARGET, &post)?;
    if let Some(efi) = layout.efi.as_deref() {
        report_progress("Checking the UEFI boot entries");
        ensure_efi_boot_entry(efi);
    }

    report_progress("Finalizing installation");
    Ok(())
}

pub fn execute(config: InstallConfig) -> Result<(), String> {
    install_cancel_handlers();
    report_progress("Checking installation requirements");
    require_root()?;
    validate_identity(&config)?;
    let online = internet_available();
    if cancellation_requested() {
        return Err("Installation cancelled by the user.".into());
    }
    if !online {
        check_offline_source(&config.desktop)?;
        eprintln!("No internet connection. Continuing with the AetherOS live system already on this ISO.");
    }
    if Command::new("mountpoint").args(["-q", TARGET]).status().map(|s| s.success()).unwrap_or(false) {
        return Err("The installer target mountpoint is already in use. Unmount it and retry.".into());
    }
    // Legacy BIOS boot has no EFI partition and no NVRAM entry. Detect the
    // firmware the live media booted with and write the matching bootloader.
    let uefi = firmware_is_uefi();
    if !uefi && !bios_boot_supported() {
        return Err("This computer starts in Legacy (BIOS) mode, and AetherOS can install a Legacy bootloader on amd64 only. Boot the live USB in UEFI mode.".into());
    }
    println!("Firmware mode: {}.", if uefi { "UEFI" } else { "Legacy (BIOS)" });

    report_progress("Preparing the selected disk layout");
    let layout = match config.mode {
        Mode::Clean => prepare_clean_disk(&config.disk, &config.confirmation, uefi)?,
        Mode::DualBoot | Mode::Manual => {
            let root = config.root_partition.as_deref().ok_or("A dedicated Linux root partition is required.")?;
            prepare_existing_partitions(root, config.efi_partition.as_deref(), &config.confirmation, uefi)?
        }
    };

    install_system(&config, &layout, online)
}

pub fn internet_available() -> bool {
    Command::new("curl")
        .args(["-fsSI", "--max-time", "5", "https://deb.debian.org/debian/"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_paths_reject_shell_metacharacters() {
        assert!(safe_device("/dev/nvme0n1"));
        assert!(safe_device("/dev/sda"));
        assert!(!safe_device("/dev/sda;rm"));
        assert!(!safe_device("/dev/../sda"));
        assert!(!safe_device("sda"));
    }

    #[test]
    fn usernames_are_restricted() {
        let config = InstallConfig {
            mode: Mode::Clean,
            disk: "/dev/sda".into(),
            root_partition: None,
            efi_partition: None,
            username: "Aether;rm".into(),
            hostname: "aetheros".into(),
            timezone: "Etc/UTC".into(),
            desktop: "XFCE".into(),
            locale: "en_US.UTF-8".into(),
            keyboard: "us".into(),
            confirmation: String::new(),
            detect_os: true,
        };
        assert!(validate_identity(&config).is_err());
    }
}
