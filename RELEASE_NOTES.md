# AetherOS Linux 1.1.0 Beta

A clean, fast Debian 13 (Trixie) Linux distribution with a unified dark aesthetic, custom branding, and ready-to-use desktop editions out of the box.

> **Beta Release:** `1.1.0-beta` — test in a virtual machine or live USB before installing on your primary machine.

## Available Editions

- **XFCE Edition** (`AetherOS-13.8.0-amd64-XFCE.iso`) — Lightweight and fast desktop for everyday use and older hardware.
- **GNOME Edition** (`AetherOS-13.8.0-amd64-GNOME.iso`) — Modern GNOME desktop with **AetherHub**, dark theme by default, and pre-installed extensions.
- **i3 Edition** (`AetherOS-13.8.0-amd64-i3.iso`) — Tiling window manager edition with custom configuration, curated wallpapers, and a first-login keybinding cheatsheet.

---

## What's New in 1.1.0 Beta

- **New i3 Edition**: Added an `i3` tiling desktop edition featuring a custom `kilib1k` config, `img2` color palette, `~/wallpapers` collection, and a first-login cheatsheet.
- **Better Laptop & Hardware Support**: Added Wi-Fi, Bluetooth, audio (`firmware-sof-signed`, `firmware-intel-sound`, `alsa-ucm-conf`), Intel Bay Trail / Iris GPU drivers, and power/input packages for laptops including **ASUS X751MA** and **Honor GDG-X** (`Intel Wireless-AC 9560`, `Realtek ALC256`).
- **Custom GRUB & Boot Theme**: Added a dedicated AetherOS GRUB theme with automatic max resolution, updated GRUB/isolinux/syslinux splash backgrounds, Plymouth boot splash, and Ventoy USB boot compatibility.
- **Visual & Icon Polish**: Replaced remaining Debian emblems/logos in GNOME About, added Papirus icon theme, orange accent styling, Kitty terminal, and updated Fastfetch ASCII logo across all editions.
- **Direct `.iso` Downloads**: Releases under 1,900 MiB are now published directly as ready-to-use `.iso` files without unnecessary `.part-01` splitting.

---

## How to Download & Verify

1. Download the `AetherOS-13.8.0-amd64-<EDITION>.iso` file for your chosen edition (`XFCE`, `GNOME`, or `i3`) and `SHA256SUMS` from this release.
2. Verify the checksum:

```bash
sha256sum --ignore-missing -c SHA256SUMS
```

*(If a future release exceeds 1,900 MiB and is split into `.iso.part-*` files, combine them first with `cat AetherOS-13.8.0-amd64-<EDITION>.iso.part-* > AetherOS-13.8.0-amd64-<EDITION>.iso`.)*

3. Flash the `.iso` to a USB drive (Balena Etcher, Rufus, Ventoy, or `dd`) or test it in a virtual machine.

---

*AetherOS is an independent project and is not affiliated with Debian.*
