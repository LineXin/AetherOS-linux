# AetherOS Linux 1.2.1

A clean, fast Debian 13 (Trixie) Linux distribution with a unified dark aesthetic, custom branding, and ready-to-use desktop editions out of the box.

> **Release:** Try test on virtual machine. If you want to install in native PC, try with your own risk.

## Available Editions

- **XFCE Edition** (`AetherOS-1.2.1-<ARCH>-XFCE.iso`) — Lightweight and fast desktop for everyday use and older hardware.
- **GNOME Edition** (`AetherOS-1.2.1-<ARCH>-GNOME.iso`) — Modern GNOME desktop with **AetherHub**, dark theme by default, and pre-installed extensions.
- **i3 Edition** (`AetherOS-1.2.1-<ARCH>-i3.iso`) — Tiling window manager edition with custom configuration, curated wallpapers, and a first-login keybinding cheatsheet.

---

## What's New in 1.2.1

- **AetherOS Installer (0.2)** — the installer instead of Calamares, based on Rust and GTK4
- **ARM64 Live ISOs** — XFCE, GNOME, and i3 editions can now be built and published for `arm64` (UEFI boot) alongside `amd64`
- **Boot branding refresh** — the GRUB/UEFI and isolinux/syslinux splash screens now use the current AetherOS logo, the dark selection panel was removed, and the stale logo that flashed for a moment when booting an installed system is gone

---

## How to Download & Verify

1. Download the `AetherOS-1.2.1-<ARCH>-<EDITION>.iso` file (`ARCH` is `amd64` or `arm64`) for your chosen edition (`XFCE`, `GNOME`, or `i3`) and `SHA256SUMS` from this release.
2. Verify the checksum:

```bash
sha256sum --ignore-missing -c SHA256SUMS
```

*(If a future release exceeds 1,900 MiB and is split into `.iso.part-*` files, combine them first with `cat AetherOS-1.2.1-<ARCH>-<EDITION>.iso.part-* > AetherOS-1.2.1-<ARCH>-<EDITION>.iso`.)*

3. Flash the `.iso` to a USB drive (Balena Etcher, Rufus, Ventoy, or `dd`) or test it in a virtual machine.

---

*AetherOS is an independent project and is not affiliated with Debian.*
