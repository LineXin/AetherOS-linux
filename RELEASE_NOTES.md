## AetherOS Linux 2.1.0

This release adds six desktop editions and extends the ARM64 builds. Every edition
is available for `amd64` and `arm64`.

### New desktop editions

- **IceWM**, **MATE**, **Cinnamon**, **LXQt**, **Openbox** and **Fluxbox** join
  XFCE, GNOME and i3. Each one has its own package manifest and ISO
  (`AetherOS-2.1.0-<ARCH>-<EDITION>.iso`).
- All desktops use the new **AetherM3** look: flat Material 3 surfaces, rounded
  controls and the AetherOS orange accent. The themes use only solid colours
  (no blur, transparency or heavy shadows), so they stay fast on weak hardware.
- The native installer now lists all nine desktops. Online installations use the
  package manifest of the selected desktop (`/etc/aetheros/desktops/`); offline
  installations still clone the desktop of the booted ISO.
- The installer window adapts to small screens (for example ARM phones with a
  720x1600 panel): it hides the step rail, shrinks the margins and starts at the
  monitor size.

### System updates

- New `aetheros-update` command updates the whole system in one step
  (`sudo aetheros-update --yes`; `--check` lists available updates).
- AetherHub has a new **Updates** page with **Check for Updates** and
  **Update System** buttons that run the new command.

### ARM64

- The new desktop editions build and run on ARM64 as well, with packages
  verified for `arm64` (Debian Trixie).
- The ARM64 live image includes `f2fs-tools` for phone ports that use an f2fs
  root filesystem.

## AetherOS Linux 2.0.0 (Codename: Nova)

A major release focused on a complete native installer redesign, a refined XFCE desktop experience, refreshed boot branding, and expanded ARM64 support.

> **Important:** Test the ISO in a virtual machine before installing it on physical hardware. Installation can erase or format selected disks and partitions. Back up your data first.

## What's New

### Aether Installer — Material 3 Expressive

- Replaced the previous Calamares-based installation flow with **Aether Installer**, a native Rust + GTK4 application.
- Completely redesigned the interface around **Material 3 Expressive**, with AetherOS colors, rounded components, animated transitions, and a nine-step installation flow.
- Added three installation modes:
  - **Clean Install** — creates a GPT layout with an EFI System Partition and an ext4 root partition.
  - **Dual Boot** — installs to an existing Linux partition and reuses an existing EFI System Partition.
  - **Manual** — lets users select existing root and EFI partitions.
- Added a final destructive-operation confirmation that identifies the disk or partition that will be erased or formatted.
- Added dynamic language, time-zone, and keyboard-layout choices sourced from the live system, with validation in the privileged installation engine.
- Added live installation logs and a collapsible **Show logs** panel.
- Replaced the animated progress wave with a smooth native progress bar and truthful stage-based status updates.
- Added graceful cancellation: the installer stops pending backend work, handles termination safely, and attempts to unmount temporary filesystems.
- Improved error visibility, reduced-motion support, page sizing, and installation-state handling.
- Added dual-boot OS detection through os-prober and improved UEFI bootloader selection.

### Desktop Experience

- Refined the XFCE edition with a GNOME-inspired layout: a top panel, auto-hiding dock, compositing, shadows, and a coordinated Arc-Dark, Adwaita, and Cantarell appearance.
- Added two AetherOS wallpapers and improved wallpaper deployment for fresh user profiles.
- Reworked the wallpaper helper to configure all detected monitors and workspaces, fixing cases where the desktop background remained empty.
- Updated XFCE defaults and panel configuration across both system-wide settings and the default user profile.

### Boot & Visual Identity

- Refreshed GRUB and UEFI boot branding with the current AetherOS logo.
- Removed the outdated dark selection panel from the GRUB background.
- Updated the isolinux and syslinux splash screens and fixed boot-hint glyphs that previously rendered as boxes.
- Removed the stale logo flash during installed-system startup.

### ARM64 Support

- Added ARM64 Live ISO builds alongside AMD64.
- Added an ARM64-specific package manifest and architecture-aware build and repack scripts.
- Added native ARM64 GitHub Actions runners for release builds.
- Updated installer, netinstall, and bootloader helpers to select ARM64-compatible packages and UEFI targets.
- ARM64 editions use UEFI boot; AMD64 editions support BIOS and UEFI boot.

## Available Editions

Each edition is available for `amd64` and `arm64`:

- **XFCE** — lightweight desktop with the refreshed AetherOS layout.
- **GNOME** — modern GNOME desktop with AetherHub and pre-installed extensions.
- **i3** — keyboard-driven tiling window manager with a custom configuration.

ISO naming format: `AetherOS-2.0.0-<ARCH>-<EDITION>.iso`.

## Download & Verify

1. Download the ISO for your architecture (`amd64` or `arm64`) and desktop edition (`XFCE`, `GNOME`, or `i3`), together with `SHA256SUMS`, from the GitHub Releases page.
2. Verify the downloaded files:

```bash
sha256sum --ignore-missing -c SHA256SUMS
```

3. Write the ISO to a USB drive using Etcher, Rufus, Ventoy, or `dd`, or boot it in a virtual machine.

If an ISO is split into `.iso.part-*` files, join the parts before writing it:

```bash
cat AetherOS-2.0.0-<ARCH>-<EDITION>.iso.part-* > AetherOS-2.0.0-<ARCH>-<EDITION>.iso
```

**Boot requirements:** ARM64 editions require UEFI. AMD64 editions support both legacy BIOS and UEFI.

## Installer Notes

- Dual Boot does not resize Windows partitions or create a Linux partition automatically. Create a dedicated Linux root partition beforehand.
- Manual and Dual Boot modes format the selected root partition as ext4. The selected EFI partition is reused and is not formatted.
- Clean Install erases the entire selected disk.
- Separate `/home` and swap partition layouts are not currently supported.
- Secure Boot compatibility has not yet been verified.
- Cancelling an installation cannot restore data that has already been formatted or overwritten.

*AetherOS is an independent project and is not affiliated with Debian.*
