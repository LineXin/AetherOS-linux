# Aether Installer

A native Rust + GTK4 installer for AetherOS. AetherOS 2.2.0 ships a dedicated
**Graphical Installer edition** (`AetherOS-2.2.0-<ARCH>-INSTALLER.iso`) that
boots a small XFCE live session and starts this installer automatically. The
installer is also available in every desktop edition through the **Install
AetherOS** application entry.

## Wizard

The GTK4 wizard has ten pages and an AetherOS Material 3 Expressive visual
system (dark slate surfaces, the AetherOS orange accent, rounded selection
cards, animated page transitions and reduced-motion support):

1. **Welcome**
2. **Language and time zone** — populated from the UTF-8 entries in
   `/usr/share/i18n/SUPPORTED` and from `timedatectl` / `/usr/share/zoneinfo`.
3. **Keyboard layout** — from the installed XKB rules.
4. **Desktop** — nine desktop editions: XFCE, GNOME, i3, IceWM, MATE,
   Cinnamon, LXQt, Openbox and Fluxbox.
5. **Disk setup** — three installation modes:
   - **Clean:** creates a GPT layout: a 512 MiB EFI System Partition and an
     ext4 root partition on UEFI, or a 1 MiB BIOS boot partition and an ext4
     root partition on Legacy BIOS. The whole selected disk is erased.
   - **Dual Boot:** formats an existing dedicated Linux root partition and
     reuses an existing EFI System Partition on UEFI; on Legacy BIOS the field
     is left empty.
   - **Manual:** lets the user specify an existing root partition and, on UEFI,
     an EFI partition on the same physical disk.
6. **Bootloader** — shows the firmware mode detected from `/sys/firmware/efi`
   (UEFI with the signed shim + GRUB chain, or Legacy BIOS with GRUB
   `i386-pc`). A checkbox controls whether `os-prober` adds other operating
   systems to the GRUB menu. The installer writes the bootloader only after the
   final confirmation.
7. **About AetherOS**
8. **Network** — checks the connection to `deb.debian.org` off the GTK main
   thread.
9. **Review and install** — asks for the account details, performs a final
   destructive-operation acknowledgement and shows live installation progress,
   logs and a safe cancel action.
10. **Complete** — reports success and offers a **Restart computer** button
    (`systemctl reboot`). The button reports a clear message if the system
    does not accept the restart request.

## Engine

- Installation backend: `/usr/local/bin/aether-install-engine`, started through
  `pkexec`.
- The GUI passes the optional trailing argument `detect-os=yes|no` after the
  confirmation token. Old command lines without it keep working and default to
  `detect-os=yes`.
- Online mode installs the Debian 13 (Trixie) base with `debootstrap` and then
  installs the selected desktop from `/etc/aetheros/desktops/<desktop>.txt`.
- Offline mode copies the live AetherOS filesystem with `rsync`, but only when
  the selected desktop and the required boot tools are present in the live ISO.
- UEFI: signed shim + GRUB (`--uefi-secure-boot` with a fallback to plain GRUB),
  removable-media fallback loader and an `efibootmgr` boot entry.
- Legacy BIOS (amd64): GRUB `i386-pc`, with a BIOS boot partition on GPT.
- ARM64: UEFI only, `arm64-efi`.
- The engine copies the AetherOS assets to the target, including AetherHub,
  AetherStore, AetherOS First Boot Setup and the restricted helpers.
- Language, keyboard layout, time zone, username, hostname and the
  confirmation token are validated by the engine.

## Interface and progress reporting

Language choices come from `/usr/share/i18n/SUPPORTED`, time zones from
`timedatectl` (with a `/usr/share/zoneinfo` fallback) and keyboard layouts from
the installed XKB rules.

The installation screen uses GTK's native indeterminate progress bar because
the backend reports real operation boundaries, not byte-level completion. The
engine emits flushed `AETHER_PROGRESS:<stage>` lines; stdout and stderr are
streamed to an expandable **Show logs** panel.

Before installation, a final acknowledgement dialog identifies the disk or
root partition that will be erased/formatted. The engine retains its
confirmation-token validation; the GUI generates the token only after the
explicit acknowledgement.

During installation, **Cancel** asks the backend to stop its process group.
The engine handles SIGTERM in normal control flow so its mount guard can
attempt to unmount temporary filesystems. Cancellation can still leave a
partially installed target; it does not restore data already formatted or
overwritten.

GTK transitions follow the desktop animation preference. The progress
indicator runs only during installation and does not perform I/O on the GTK
main thread.

## Important limitations

- Dual Boot does not shrink Windows partitions or create a new partition
  automatically. Create a dedicated Linux root partition in advance; select it
  in the installer. The EFI partition is reused and is not formatted.
- Manual mode supports one ext4 root partition plus one existing FAT32 EFI
  partition. Separate /home and swap layouts are not implemented.
- The root partition selected in Dual Boot or Manual mode is formatted as
  ext4. Do not select a partition containing files you want to keep.
- Clean mode erases the complete selected disk.
- Offline installation copies the desktop environment already included in the
  booted ISO. For example, an XFCE ISO can only be installed offline as XFCE.
- Secure Boot compatibility depends on the firmware. The ISO ships the signed
  shim chain when Debian provides it; if the firmware refuses the loader,
  disable Secure Boot or use the plain UEFI loader path.
- Installation failures after formatting can leave the target partially
  installed. Back up important files before using the installer.
- The **Restart computer** button calls `systemctl reboot`; if the desktop
  session does not allow it, the installer asks the user to restart manually.

Test the ISO and the installer in a disposable UEFI/Legacy virtual machine
before using them on a computer with important data.

## Build dependencies (Debian 13)

```sh
sudo apt install cargo rustc pkg-config libgtk-4-dev
```

## Build

```sh
cargo build --release
cargo test --bin aether-install-engine
```

The installer CI runs a release-mode build and the engine unit tests.

The ISO build installs both binaries:
- `/usr/local/bin/aether-installer` — GTK4 wizard
- `/usr/local/bin/aether-install-engine` — privileged installation backend

The GUI starts the backend through `pkexec`. The backend reads the account
password from standard input; it is not placed in process arguments or logs.

## Graphical Installer edition

`scripts/build.sh installer` (or `build-iso.yml` with edition `installer`)
builds `AetherOS-2.2.0-<ARCH>-INSTALLER.iso`. It adds the kernel parameter
`aetheros.installer=1` to the live boot command line. The autostart entry
`/etc/xdg/autostart/aetheros-live-installer.desktop` starts
`/usr/local/bin/aether-installer` only when that parameter is present, so
normal live sessions and installed systems are not affected.
