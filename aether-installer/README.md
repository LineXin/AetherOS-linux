# Aether Installer

Native installer interface for AetherOS, written in Rust and GTK4.

## Current status: UI preview

This first version establishes the nine-step wizard and AetherOS visual identity. It currently provides:
- Welcome screen
- Language and time-zone selectors
- Keyboard layout selector
- Desktop environment selector (XFCE, GNOME, i3)
- Read-only disk discovery using `lsblk`
- AetherOS project and developer introduction (LineXin and Kilib1k)
- Optional internet connectivity check
- Installation and completion screens

**Important:** this preview does not partition disks, format filesystems, install Debian, configure users, or install a bootloader. The disk page is read-only. Do not treat the final screen as a completed OS installation.

## Build dependencies (Debian 13)

```sh
sudo apt install cargo rustc pkg-config libgtk-4-dev
```

## Build and run

```sh
cargo build --release
cargo run
```

The next implementation milestone is a separately testable installation engine with explicit disk-operation plans, safeguards, dual-boot detection, manual partitioning, base-system installation, bootloader setup and failure recovery. The GUI must not enable disk-writing actions until that engine is implemented and tested.
