# Aether Installer

A native Rust + GTK4 installer for AetherOS.

## Implemented in this branch

- Nine-step GTK4 wizard with AetherOS branding.
- Language, time-zone, keyboard and desktop selection.
- Disk discovery through `lsblk`.
- Three installation modes:
  - **Clean:** creates a GPT layout with a 512 MiB EFI System Partition and an ext4 root partition. The entire selected disk is erased.
  - **Dual Boot:** uses a dedicated Linux root partition that the user has already created, and reuses an existing EFI System Partition. GRUB runs `os-prober` to look for other operating systems.
  - **Manual:** lets the user specify an existing root partition and EFI partition. Both must belong to the same physical disk.
- A final destructive-operation acknowledgement dialog before installation:
  - Clean: identifies the whole disk that will be erased.
  - Dual Boot / Manual: identifies the root partition that will be formatted and confirms the EFI partition is reused.
  - Requires an explicit checkbox acknowledgement; the engine's existing confirmation validation remains in place.
- Administrator authorization through `pkexec`.
- Debian 13 base installation through `debootstrap` when online.
- Offline mode copies the live AetherOS filesystem to the target with `rsync`, but only when the selected desktop and required boot tools are present in the ISO.
- User creation, password setup, hostname, locale, timezone, keyboard, fstab, initramfs, NetworkManager and UEFI GRUB setup.
- Dual-boot GRUB OS detection.
- Unit tests for device-path and identity validation.

## Interface and progress reporting

The GTK4 wizard uses an AetherOS-specific Material 3 Expressive visual system: a dark slate surface hierarchy, the existing orange brand accent, a persistent nine-step navigation rail, rounded selection cards, and animated page/component states. Pages size to their content rather than inheriting the height of the tallest wizard page; longer pages use a bounded scroll area. The default window size is tuned for 1280×800 displays.

Language choices are populated from the live system's UTF-8 entries in `/usr/share/i18n/SUPPORTED`, time zones from `timedatectl` (with a `/usr/share/zoneinfo` fallback), and keyboard layouts from the installed XKB rules. The privileged engine validates the selected locale and keyboard layout against the same system data.

The installation screen uses GTK's native indeterminate progress bar because the backend does not expose reliable byte-level or percentage completion. The engine emits flushed `AETHER_PROGRESS:<stage>` lines at real operation boundaries, while stdout and stderr are streamed to an expandable **Show logs** panel.

Before installation, a final acknowledgement dialog identifies the disk or root partition that will be erased/formatted and states that users are responsible for backups and target selection. The engine retains its confirmation-token validation; the GUI generates the token only after the explicit acknowledgement.

During installation, **Cancel** asks the backend to stop its process group. The engine handles SIGTERM in normal control flow so its mount guard can attempt to unmount temporary filesystems. Cancellation can still leave a partially installed target; it does not restore data already formatted or overwritten.

GTK transitions follow the desktop animation preference. The progress indicator runs only during installation and does not perform I/O on the GTK main thread.

## Important limitations

- **UEFI only.** Legacy BIOS installation is not implemented. The installer selects the matching UEFI target at build time (`x86_64-efi` on amd64 ISOs, `arm64-efi` on arm64 ISOs).
- Dual Boot does not shrink Windows partitions or create a new partition automatically. Create a dedicated Linux root partition in advance; select it in the installer. The EFI partition is reused and is not formatted.
- Manual mode currently supports one ext4 root partition plus one existing FAT32 EFI partition. Separate /home and swap layouts are not implemented.
- The root partition selected in Dual Boot or Manual mode is formatted as ext4. Do not select a partition containing files you want to keep.
- Clean mode erases the complete selected disk.
- Offline installation copies the desktop environment already included in the booted ISO. For example, an XFCE ISO can only be installed offline as XFCE.
- Secure Boot compatibility has not yet been verified.
- Installation failures after formatting can leave the target partially installed. Back up important files before using the installer.

This is an initial functional engine, not a substitute for testing in a disposable UEFI virtual machine before using it on a computer with important data.

## Build dependencies (Debian 13)

```sh
sudo apt install cargo rustc pkg-config libgtk-4-dev
```

## Build

```sh
cargo build --release
cargo test --bin aether-install-engine
```

The installer CI also runs a release-mode build and the engine unit tests on pull requests.

The ISO build script installs both binaries:
- `/usr/local/bin/aether-installer` — GTK4 wizard
- `/usr/local/bin/aether-install-engine` — privileged installation backend

The GUI starts the backend through `pkexec`. The backend reads the account password from standard input; it is not placed in process arguments or logs.
