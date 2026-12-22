## AetherOS Linux 2.2.0 (Codename: Nova)

AetherOS 2.2.0 adds a dedicated Graphical Installer edition, the first beta of
AetherStore, AetherOS First Boot Setup and AetherDeploy for Windows. All
AetherOS 2.1.0 desktop editions and features are preserved.

> **Important:** Test every ISO and AetherDeploy in a virtual machine before
> using it on a computer with important data. Installation erases or formats
> the selected disk or partition. Back up your files first.

### Graphical Installer edition

- New edition `AetherOS-2.2.0-<ARCH>-INSTALLER.iso` (amd64 and arm64). It boots
  a small XFCE live session and starts the AetherOS graphical installer
  automatically through the kernel parameter `aetheros.installer=1`.
  Normal live sessions and installed systems are not affected.
- Aether Installer 0.3 adds a **Bootloader** page: it shows the detected
  firmware mode (UEFI with signed shim + GRUB, or Legacy BIOS with GRUB
  `i386-pc`) and lets the user control `os-prober`. The engine accepts the
  optional `detect-os=yes|no` argument; old command lines still work.
- The completion page has a **Restart computer** button (`systemctl reboot`)
  with a clear message if the desktop session refuses the restart.
- The engine copies AetherStore, First Boot Setup, their helpers, desktop
  entries and sudoers files to online-installed systems.
- **Network** page: the installer can now connect to Wi-Fi (scan, hidden
  network name and password) and to Ethernet (DHCP) from the wizard, through
  the restricted helper `/usr/local/sbin/aetheros-network-ctl` and
  `/etc/sudoers.d/aetheros-network`. Live sessions enable NetworkManager and
  let it manage all interfaces. The Internet check runs automatically after a
  connection succeeds.
- The wizard keeps all earlier functions: language and time zone, keyboard,
  nine desktops, disk setup, Clean/Dual Boot/Manual modes, offline and online
  installation, progress, logs, cancellation and the explicit destructive
  confirmation.

### AetherStore Beta

- New native GTK4/Rust application **AetherStore** (version 0.1.0).
- Catalog from the real APT repositories (`apt-cache dumpavail`), grouped by
  Debian archive sections: Internet, Graphics, Office, Development,
  Sound & Video, Games, System, Utilities, Accessibility, Science & Education.
- Search, package details, install, remove, installed applications list,
  per-package updates and **Upgrade All**, plus **Refresh Lists**
  (`apt-get update`).
- Privileged operations use the restricted helper
  `/usr/local/sbin/aetherstore-ctl` through `/etc/sudoers.d/aetherstore`. The
  helper validates every package name against APT/dpkg.
- No AetherOS-specific APT repository is invented: the catalog shows only
  packages that exist in the repositories configured on the system.

### AetherOS First Boot Setup

- New native GTK4/Rust wizard that runs once on a new installation.
- Pages: welcome, language, region, time zone, keyboard, account, internet,
  desktop session and finish.
- Region and time zone lists come from `iso3166.tab` and `zone.tab`; language
  from `/usr/share/i18n/SUPPORTED`; keyboard from the XKB rules; desktop
  sessions from `/usr/share/xsessions`.
- Account creation/update and system changes go through
  `/usr/local/sbin/aetheros-firstboot-ctl` and
  `/etc/sudoers.d/aetheros-firstboot`.
- The wizard exits on the live media and after completion
  (`/var/lib/aetheros/firstboot-done`).

### AetherDeploy for Windows

- New PowerShell + WPF application in `aetherdeploy/` (`AetherDeploy.cmd`
  launcher) for Windows 10/11. No extra runtime is required. The release also
  ships the compiled 64-bit `AetherDeploy.exe` (built with PS2EXE in CI) and
  `AetherDeploy-2.2.0.zip` with both versions.
- **Download from GitHub release:** on the Image step the user chooses a
  desktop (XFCE, MATE, GNOME, Cinnamon, LXQt, i3, IceWM, Openbox, Fluxbox or
  the Graphical Installer edition) and downloads the matching amd64 image from
  the latest `LineXin/AetherOS-linux` GitHub release. Split `.part-NN` assets
  are combined, `SHA256SUMS` is verified, files are saved to
  `Downloads\AetherOS` and the download can be cancelled before any disk is
  touched.
- Material 3 inspired dark WPF theme: rounded cards, pill buttons, tonal
  surfaces and the AetherOS orange accent.
- ISO validation: mounts the ISO read-only and checks AetherOS live files,
  kernel/initrd names, squashfs and UEFI/BIOS boot files.
- Hardware compatibility checks: Administrator, 64-bit Windows, UEFI or
  Legacy BIOS, Secure Boot, memory, Windows system disk, GPT, free space.
- **Additional disk:** writes the hybrid AetherOS ISO to a separate HDD/SSD,
  preserving Windows on the other disk. Disks that hold Windows or the running
  system are excluded and refused. Requires a checkbox and the exact text
  `ERASE DISK <N>` before the write starts.
- **Main disk (UEFI only, experimental):** copies the ISO to
  `C:\AetherOS\aetheros.iso`, adds GRUB files to the EFI System Partition and
  creates a one-time Windows Boot Manager entry that is placed last in the
  firmware boot order. Partitions and Windows files are not modified. On the
  next reboot the AetherOS installer starts once; after that Windows Boot
  Manager is first again, so later restarts no longer return to the live
  installer. First Boot Setup runs on the first login of the installed system.
  A **Remove prepared boot environment** action removes the entry and added
  files.
- Fixes after the first 2.2.0 ISO test:
  - Aether Installer: the **Continue** button on the **Network** page now opens
    the review page again (it used to skip navigation, so the button looked
    dead), and installation starts only from the review page.
  - Aether Installer: the window now fits the monitor workarea, so it is no
    longer larger than the screen on 1024x768 and other MATE sessions.
  - AetherOS Welcome and First Boot Setup detect a live session by `boot=live`
    and an overlay root, not only by `/run/live/medium`. An installed system no
    longer shows **Install System** in Welcome and First Boot Setup starts on
    the installed system.
  - Aether Installer: the **Network** page used to offer only a connection
    check, so the Installer edition could not join Wi-Fi or bring up Ethernet.
    It now has Wi-Fi scan/connect and Ethernet connect controls, and the live
    image runs NetworkManager with all interfaces managed.
- Legacy BIOS is handled by the additional-disk method; main-disk preparation
  refuses Legacy BIOS with a clear message.
- The core logic is tested on `windows-latest` in CI. Real disk writes and the
  prepared boot environment have not been tested on physical hardware yet.

### Interface and theme

- AetherStore and First Boot Setup use theme-aware GTK4 CSS
  (`@theme_bg_color`, `@theme_fg_color`, `@theme_base_color`) with the
  AetherOS orange accent, rounded cards and the same typography as the
  installer. They follow the system light/dark theme.
- The installer keeps its dark Material 3 Expressive AetherOS identity.

### Build, CI and packaging

- All edition workflows include the `installer` edition; default versions and
  ISO names use `2.2.0`.
- `scripts/build.sh` and `scripts/repack-latest.sh` build AetherStore and
  AetherOS First Boot Setup and the installer edition.
- New workflow `AetherOS 2.2 CI` checks all Rust apps, installer engine tests,
  shell helpers, sudoers rules, desktop entries, ASCII-only PowerShell files,
  Windows PowerShell parsing and the AetherDeploy core tests.

## AetherOS Linux 2.1.0 (Old version)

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
