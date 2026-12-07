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
- Typed destructive-operation confirmation:
  - Clean: `ERASE /dev/DEVICE`
  - Dual Boot / Manual: `FORMAT /dev/ROOT_PARTITION`
- Administrator authorization through `pkexec`.
- Debian 13 base installation through `debootstrap` when online.
- Offline mode copies the live AetherOS filesystem to the target with `rsync`, but only when the selected desktop and required boot tools are present in the ISO.
- User creation, password setup, hostname, locale, timezone, keyboard, fstab, initramfs, NetworkManager and UEFI GRUB setup.
- Dual-boot GRUB OS detection.
- Unit tests for device-path and identity validation.

## Interface and progress reporting

The GTK4 wizard uses an AetherOS-specific Material 3 Expressive visual system: a dark slate surface hierarchy, the existing orange brand accent, a persistent nine-step navigation rail, rounded selection cards, and animated page/component states. The installation activity indicator is rendered with Cairo in a GTK4 DrawingArea; it is indeterminate by design because the engine reports operation changes rather than byte-level or percentage completion.

The privileged engine emits flushed `AETHER_PROGRESS:<stage>` lines on standard output at meaningful operation boundaries. The GUI consumes these events while the backend runs in a worker thread. These are operation labels, not estimates of elapsed work or invented percentages. Existing command-line arguments and the installation mode contract are unchanged.

GTK animation follows the desktop `gtk-enable-animations` setting. The progress animation is only active during installation, and its drawing callback does not perform I/O or block the GTK main loop.

## Important limitations

- **UEFI amd64 only.** Legacy BIOS installation is not implemented.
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

The ISO build script installs both binaries:
- `/usr/local/bin/aether-installer` — GTK4 wizard
- `/usr/local/bin/aether-install-engine` — privileged installation backend

The GUI starts the backend through `pkexec`. The backend reads the account password from standard input; it is not placed in process arguments or logs.
