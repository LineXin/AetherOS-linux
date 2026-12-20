# AetherOS 2.2.0 — components, integration and test status

AetherOS 2.2.0 is built on the existing AetherOS 2.1.0 architecture. It adds
four components and keeps the existing editions, XFCE, the GDM logo and the
live-build configuration intact.

## 1. AetherOS Graphical Installer

### What changed

- `aether-installer` (Rust + GTK4) is now version 0.3.0 with ten wizard pages.
  The new page 6 **Bootloader** shows the firmware mode detected from
  `/sys/firmware/efi` and adds a real option: **Detect other operating systems
  and add them to the boot menu (os-prober)**.
- The GUI passes the optional trailing argument `detect-os=yes|no` to
  `/usr/local/bin/aether-install-engine`. The engine sets
  `GRUB_DISABLE_OS_PROBER=false` and runs `os-prober`, or sets
  `GRUB_DISABLE_OS_PROBER=true` and skips it. Command lines without the extra
  argument still work and default to `detect-os=yes`.
- The completion page has a **Restart computer** button that calls
  `systemctl reboot` and reports a clear message when the system refuses it.
- New ISO edition `installer` (`AetherOS-2.2.0-<ARCH>-INSTALLER.iso`):
  - `config/packages/installer.txt` defines a small XFCE live session with
    `gparted` for partition editing.
  - `scripts/build.sh` adds `aetheros.installer=1` to `--bootappend-live` for
    this edition only.
  - `/etc/xdg/autostart/aetheros-live-installer.desktop` runs
    `/usr/local/bin/aetheros-live-installer`, which starts
    `/usr/local/bin/aether-installer` only when the kernel command line
    contains `aetheros.installer=1`. Normal live sessions and installed systems
    are not affected.
  - The installer edition skips the AetherOS Welcome autostart so only the
    installer window opens.

### Preserved behaviour

- Clean, Dual Boot and Manual modes, disk/partition validation, offline
  `rsync` copy, online `debootstrap` + desktop manifests, locale/keyboard/time
  zone validation, final acknowledgement dialog, live progress, log panel,
  safe cancellation, UEFI signed shim + GRUB, removable-media fallback loader,
  `efibootmgr` boot entry, Legacy BIOS (`grub-pc`), ARM64 UEFI and the engine
  unit tests are unchanged or extended without removal.
- XFCE and all nine desktop editions remain. The GDM logo and branding assets
  are not changed.

### Not verified yet

- Full ISO build, boot of the `installer` edition in UEFI and Legacy BIOS VMs,
  and a real installation were not run in the authoring environment. The Rust
  crates compile, the engine unit tests pass, and the shell hooks pass `sh -n`.

## 2. AetherStore Beta

- Directory `aetherstore/` (Rust + GTK4, version 0.1.0).
- Catalog: `apt-cache dumpavail` is parsed in Rust. Packages are filtered to
  application sections and grouped into 11 categories (All + 10 sections
  groups). Libraries, `-dev`, `-dbg`, `-doc`, `-data`, locale and test
  packages are hidden. The catalog is capped at 100 rows per page with a
  **Show more** button.
- State: installed packages come from `dpkg-query`; upgradable packages come
  from `apt-get -s -o Debug::NoLocking=1 upgrade`.
- Actions: `sudo -n /usr/local/sbin/aetherstore-ctl install|remove|upgrade|refresh ...`.
- Helper `/usr/local/sbin/aetherstore-ctl`:
  - root only, `DEBIAN_FRONTEND=noninteractive`, `LC_ALL=C`;
  - validates package names (`^[a-z0-9][a-z0-9+.-]+$`, no leading `-`);
  - checks availability with `apt-cache show` or installed state with
    `dpkg-query`;
  - runs `apt-get update`, `apt-get install -y`, `apt-get remove -y`,
    `apt-get upgrade -y` or `apt-get install -y --only-upgrade`.
- Sudoers: `/etc/sudoers.d/aetherstore` allows only that helper with those
  actions. Package names are still validated by the helper.
- Build: `scripts/build.sh` and `scripts/repack-latest.sh` build the binary and
  install it as `/usr/local/bin/aetherstore`.
- Desktop entry and icon: `aetherstore.desktop`, `aetherstore.svg`.
- The GUI uses theme-aware CSS (`@theme_bg_color`, `@theme_fg_color`,
  `@theme_base_color`) so it follows light and dark system themes.

### Honest limits

- The catalog shows packages from the real repositories configured on the
  system (Debian Trixie by default). AetherOS 2.2 does not add its own APT
  repository, so the store does not pretend to have an AetherOS-only catalog.
- No screenshots, ratings or reviews. Output is text. No APT lock queue.
- The app compiles and the helper passes `bash -n` and `visudo -cf`. It has
  not been exercised in a live graphical session with real install operations.

## 3. AetherDeploy (Windows)

- Directory `aetherdeploy/`: `AetherDeploy.ps1` (WPF GUI + hidden worker
  mode), `lib/AetherDeploy.Core.ps1` (logic), `tests/Test-AetherDeploy.ps1`,
  `AetherDeploy.cmd`, `README.md`.
- Windows PowerShell 5.1 compatible; all `.ps1` files are ASCII.
- The GUI runs long and destructive operations in a child PowerShell process
  and polls a log and a progress file from a WPF timer. The window stays
  responsive and shows a live log.
- Safety:
  - Additional disk: system/Windows disks are excluded from the list and
    rejected again in `Write-AetherDeployRawIso`; requires the checkbox and the
    exact text `ERASE DISK <N>`; requires at least 16 GB.
  - Main disk: no partitioning; requires UEFI, GPT system disk and enough free
    space; copies the ISO, GRUB files and a generated `grub.cfg`; creates a
    separate BCD entry with a one-time `{fwbootmgr} bootsequence`; stores state
    for **Remove prepared boot environment**.
  - All failures show the error and return to the options page with
    confirmations reset.
- Main-disk boot chain: the generated GRUB config loopback-mounts
  `C:\AetherOS\aetheros.iso` from NTFS, loads the real kernel/initrd names found
  in the image with `boot=live ... findiso=/AetherOS/aetheros.iso
  aetheros.installer=1`, and falls back to the Windows Boot Manager entry. The
  parameter `aetheros.installer=1` makes AetherOS start the graphical installer
  automatically. The installer itself asks for the target disk and erases it
  only after the user confirms inside the installer. After installation,
  AetherOS First Boot Setup runs on the first login.
- Limits: main-disk method is UEFI + GTP only and experimental; Secure Boot may
  need to be disabled if the firmware refuses the signed loader; Legacy BIOS
  uses the additional-disk method; raw ISO written to a disk is a live image,
  not an installed system.

### Verified

- PowerShell files parse with the Windows PowerShell parser and with
  PowerShell 7.4.6 (checked locally).
- `tests/Test-AetherDeploy.ps1`: 23 checks pass locally (PowerShell 7.4.6,
  synthetic folder for ISO inspection) and run in CI on `windows-latest` with
  Windows PowerShell 5.1.

### Not verified

- Real disk writes (`diskpart`, raw `\\.\PhysicalDriveN` write), `mountvol`,
  `bcdedit` entry creation, the GRUB loopback boot and a main-disk install
  were not executed in CI or on physical hardware.

## 4. AetherOS First Boot Setup

- Directory `aetheros-firstboot/` (Rust + GTK4, version 0.1.0); binary
  `/usr/local/bin/aetheros-firstboot`.
- Autostart `/etc/xdg/autostart/aetheros-firstboot.desktop` runs
  `/usr/local/bin/aetheros-firstboot --autostart`. The app exits on the live
  media (`/run/live/medium`) and after completion
  (`/var/lib/aetheros/firstboot-done`).
- Data sources: `/usr/share/i18n/SUPPORTED`, `iso3166.tab`, `zone.tab`,
  XKB `base.lst`/`evdev.lst`, `/usr/share/xsessions`, NetworkManager (`nmcli`).
- Helper `/usr/local/sbin/aetheros-firstboot-ctl` actions:
  `set-locale`, `set-timezone`, `set-keyboard`, `set-user`, `set-session`,
  `wifi`, `finish`. Each validates input. The account password is sent on
  standard input; `nmcli` receives the Wi-Fi password as an argument (noted in
  the README).
- Sudoers `/etc/sudoers.d/aetheros-firstboot` allows only the helper actions
  used by the wizard.
- The GUI uses theme-aware CSS and follows the system light/dark theme.

### Not verified

- The wizard was not run on a freshly installed system. The crate compiles;
  helper syntax and sudoers rules were validated.

## 5. Integration points

| File | Change |
| :--- | :--- |
| `scripts/build.sh` | Version 2.2.0; `installer` edition; builds AetherStore and First Boot Setup; installer boot parameter; skips installer manifest in desktop choices; removes Welcome autostart for installer edition |
| `scripts/repack-latest.sh` | Version 2.2.0; `installer` edition; builds AetherStore and First Boot Setup; skips installer manifest in desktop choices |
| `scripts/prepare-live-build.sh` | Executable bits for new helpers and `aetheros-live-installer` |
| `config/hooks/live/0100-aetheros-branding.hook.chroot` | Executable bits for new binaries; `visudo -cf` for new sudoers files |
| `config/includes.chroot/usr/local/sbin/aetheros-netinstall` | Copies new binaries, helpers, desktop entries, icon, sudoers and First Boot autostart into targets |
| `aether-installer/src/engine.rs` | `detect_os` option; copies new assets in online installs |
| `config/includes.chroot/etc/aetheros/os-release`, `etc/lsb-release` | Version 2.2.0 |
| `.github/workflows/build-iso.yml`, `release.yml`, `test-iso-novnc.yml` | Version 2.2.0 and `installer` edition |
| `.github/workflows/aether-installer-ci.yml`, `aetheros-2.2-ci.yml` | Build, syntax, sudoers, desktop entry, ASCII and AetherDeploy test checks |

## 6. Test summary

| Check | Result |
| :--- | :--- |
| `cargo check --all-targets` for `aether-installer`, `aetherhub`, `aetheros-welcome`, `aetherstore`, `aetheros-firstboot` | passed locally |
| `cargo test` for `aether-install-engine` (2 tests) | passed locally |
| `bash -n` / `sh -n` for build scripts, hooks, helpers, live autostart script | passed |
| `visudo -cf` for AetherHub, AetherStore and First Boot sudoers files | passed |
| PowerShell parser (Windows PowerShell grammar) for AetherDeploy files | passed locally (PowerShell 7.4.6 parser) |
| AetherDeploy core tests (23 checks) | passed locally |
| Full ISO builds, live boot, real installation, AetherStore package operations, First Boot Setup run, AetherDeploy disk writes / GRUB boot | not run — no VM/root/physical hardware in the authoring environment |
