# AetherOS Linux

A Debian-based Linux distribution featuring a custom system identity, **XFCE**, **GNOME**, **i3**, **IceWM**, **MATE**, **Cinnamon**, **LXQt**, **Openbox**, **Fluxbox** and a dedicated **Graphical Installer** edition, Fastfetch branding, custom wallpapers, **AetherHub**, **AetherStore Beta**, **AetherOS First Boot Setup** and **AetherDeploy** for Windows.

**PURE. FAST. REFINED.**

---

## Highlights

- **Custom Identity** — Branded `os-release`, `lsb-release`, custom GRUB theme, Plymouth boot splash, `/etc/issue`, and `aetheros` hostname integrated directly into the live squashfs root.
- **Desktop editions** — XFCE (the default edition, kept and refined), GNOME, i3, IceWM, MATE, Cinnamon, LXQt, Openbox and Fluxbox, all with the fast flat **AetherM3** Material 3 theme.
- **Graphical Installer edition** — `AetherOS-2.2.0-<ARCH>-INSTALLER.iso` boots a small XFCE live session and starts the native Rust + GTK4 installer automatically. Every other edition also ships the installer as **Install AetherOS**.
- **Aether Installer 0.3** — ten-step GTK4 wizard: welcome, language and time, keyboard, desktop, disk setup, bootloader, about, network, review and progress, completion with a **Restart computer** button. Clean, Dual Boot and Manual modes; UEFI (signed shim + GRUB, fallback loader) and Legacy BIOS (amd64) boot.
- **AetherStore Beta** — native GTK4 application store that uses the real APT repositories configured on the system: catalog, categories, search, package details, install, remove, installed list and updates. No fake repositories or invented packages.
- **AetherOS First Boot Setup** — separate GTK4 wizard that runs once on a new installation: language, region, time zone, keyboard, account, internet (NetworkManager), desktop session and finish. All changes go through a restricted helper.
- **AetherDeploy (Windows)** — PowerShell + WPF application that installs AetherOS without a USB stick. Additional-disk method writes the AetherOS image to a separate HDD/SSD and keeps Windows. Main-disk method (UEFI only, experimental) prepares a temporary GRUB/WPR boot environment on the Windows disk and starts the AetherOS installer on reboot.
- **AetherHub** — native GTK4 system settings center with a one-step system update page (`aetheros-update`).
- **Laptop Hardware Support** — built-in Intel/Realtek/Atheros/Broadcom Wi-Fi and Bluetooth firmware, Intel SOF/SST audio, and power management tools.
- **Automated CI** — GitHub Actions builds AMD64 and ARM64 Live ISOs, publishes direct `.iso` files (splitting into `.part-*` only when an image exceeds 1,900 MiB), generates `SHA256SUMS`, compiles the native apps, validates helpers/sudoers and tests the AetherDeploy core logic.

---

## Repository Layout

| Path | Purpose |
| :--- | :--- |
| `aether-installer/` | Native GTK4/Rust graphical installer (`aether-installer` v0.3.0 + `aether-install-engine`) |
| `aetherstore/` | AetherStore Beta — native GTK4/Rust application store (`aetherstore` v0.1.0) |
| `aetheros-firstboot/` | AetherOS First Boot Setup — native GTK4/Rust first-run wizard |
| `aetherdeploy/` | AetherDeploy — Windows installer (PowerShell + WPF, core logic + tests) |
| `aetherhub/` | Native GTK4/Rust settings center (`aetherhub` v0.4.0) |
| `aetheros-welcome/` | AetherOS Welcome app (native GTK4/Rust) |
| `config/includes.chroot/` | Files overlaid onto the live root filesystem (`/etc`, `/usr/local`, `/usr/share/aetheros`, themes, etc.) |
| `config/hooks/live/` | Chroot hooks executed during ISO build |
| `config/packages/` | Package manifests: `common` (amd64), `common.arm64`, `xfce`, `gnome`, `i3`, `icewm`, `mate`, `cinnamon`, `lxqt`, `openbox`, `fluxbox` and `installer` |
| `config/includes.chroot/usr/local/sbin/` | Restricted helpers: `aetheros-tune`, `aetheros-update`, `aetherstore-ctl`, `aetheros-firstboot-ctl`, `aetheros-netinstall` |
| `scripts/build.sh` | Builds Rust apps, runs `live-build` for an edition and outputs `.iso` (or split parts) |
| `scripts/repack-latest.sh` | Fast-repacks the latest release ISO with updated files, apps, packages and hooks |
| `scripts/prepare-live-build.sh` | Sets executable permissions on hooks and `/usr/local` binaries |
| `scripts/join-release-iso.sh` | Reconstructs a full `.iso` from split `.iso.part-*` files |
| `docs/AETHEROS-2.2.md` | Detailed 2.2.0 architecture, components, safety rules and test status |
| `.github/workflows/` | ISO builds and releases, `AetherOS 2.2 CI`, installer CI and QEMU + noVNC test |

---

## Downloading a Release ISO

1. Download `AetherOS-2.2.0-<ARCH>-<EDITION>.iso` (`ARCH` is `amd64` or `arm64`; `EDITION` is `XFCE`, `GNOME`, `i3`, `ICEWM`, `MATE`, `CINNAMON`, `LXQT`, `OPENBOX`, `FLUXBOX` or `INSTALLER`) and `SHA256SUMS` from the [Releases](../../releases) page.
2. Verify the checksum:

```bash
sha256sum --ignore-missing -c SHA256SUMS
```

3. If an edition is split into `.iso.part-*` files, reconstruct it first:

```bash
cat AetherOS-2.2.0-<ARCH>-<EDITION>.iso.part-* > AetherOS-2.2.0-<ARCH>-<EDITION>.iso
```

4. The ARM64 editions boot via UEFI only. Use a UEFI-capable arm64 board or VM (for example QEMU `-machine virt` with EDK2 firmware). AMD64 editions support both Legacy BIOS and UEFI.

---

## Building Locally

Requires a Debian/Ubuntu environment (native or WSL) with `live-build`, `debootstrap`, `squashfs-tools`, `xorriso`, `cargo`, `rustc`, `pkg-config`, `libgtk-4-dev` and `sudo` access. Build ARM64 editions on an ARM64 host; the CI uses native `ubuntu-24.04-arm` runners.

```bash
# Build the XFCE edition (default, amd64)
bash scripts/build.sh xfce

# Build the dedicated Graphical Installer edition
bash scripts/build.sh installer

# Build an ARM64 edition on an ARM64 host
AETHEROS_ARCH=arm64 bash scripts/build.sh xfce
```

The resulting `.iso` (or split parts) and `SHA256SUMS` are written to `output/` as `AetherOS-2.2.0-<ARCH>-<EDITION>.iso`.

---

## Graphical Installer

The native installer supports:

- **Clean** — creates a GPT layout with an EFI System Partition + ext4 root (UEFI), or a 1 MiB BIOS boot partition + ext4 root (Legacy BIOS). The whole selected disk is erased.
- **Dual Boot** — formats an existing dedicated Linux root partition and reuses the EFI System Partition (UEFI); Legacy BIOS needs no EFI partition.
- **Manual** — existing root partition and, on UEFI, an existing EFI partition.
- **Bootloader page** — shows the detected firmware mode, lets the user choose whether `os-prober` adds other operating systems, and the installer writes GRUB only after the final acknowledgement.
- **Offline installation** — copies the live AetherOS system when the selected desktop is present in the ISO.
- **Online installation** — installs Debian 13 (Trixie) with `debootstrap` and the selected desktop from the shipped manifests.
- **Completion** — **Restart computer** button (`systemctl reboot`) with a clear message if the desktop session refuses the restart.

See [aether-installer/README.md](aether-installer/README.md) for the full page list, engine arguments and limits.

---

## AetherStore Beta

AetherStore reads the real package catalog with `apt-cache dumpavail` and installed/upgradable state with `dpkg-query` and `apt-get -s upgrade`. Categories are built from Debian archive sections. Install, remove, upgrade and refresh run through `sudo -n /usr/local/sbin/aetherstore-ctl ...`; the helper validates package names against APT/dpkg and is limited by `/etc/sudoers.d/aetherstore`.

```bash
# Run after building
cargo build --release --manifest-path aetherstore/Cargo.toml
```

**Beta limits:** no screenshots/ratings, text-based operation output, no APT queueing. The catalog contains the packages from the repositories configured on the system (Debian); AetherOS does not add its own APT repository. See [aetherstore/README.md](aetherstore/README.md).

---

## AetherOS First Boot Setup

The first-boot wizard starts automatically (`/etc/xdg/autostart/aetheros-firstboot.desktop`) on a new installation and exits on the live media or after completion (`/var/lib/aetheros/firstboot-done`). It covers language, region, time zone, keyboard, account creation/update, Wi-Fi/internet and desktop session. It uses `/usr/local/sbin/aetheros-firstboot-ctl` and `/etc/sudoers.d/aetheros-firstboot`. See [aetheros-firstboot/README.md](aetheros-firstboot/README.md).

---

## AetherDeploy (Windows)

Download `AetherDeploy.exe` from the Releases page, or download the repository and run `aetherdeploy\AetherDeploy.cmd` on Windows 10/11 (it asks for Administrator rights). The window uses a Material 3 inspired dark theme.

- **Image from GitHub** — choose a desktop (XFCE, MATE, GNOME, Cinnamon, LXQt, i3, IceWM, Openbox, Fluxbox or the small Graphical Installer edition) and download the matching image from the latest GitHub release. The SHA256 checksum is verified and the download can be cancelled before any disk is touched.
- **Additional disk** — writes a verified AetherOS ISO to a separate HDD/SSD, preserving Windows on the other disk. Requires a checkbox and the exact text `ERASE DISK <N>`; the system/Windows disk is refused.
- **Main disk (UEFI only, experimental)** — copies the ISO to `C:\AetherOS\aetheros.iso`, adds GRUB files to the EFI System Partition and creates a temporary Windows Boot Manager entry. Partitions are not changed. On reboot the AetherOS installer starts automatically; the user confirms the target disk inside the installer, and First Boot Setup runs on the first login of the installed system. An **Remove prepared boot environment** action removes the entry and added files.

See [aetherdeploy/README.md](aetherdeploy/README.md) for safety rules, limits and verification status.

---

## Updating an installed system

Run `sudo aetheros-update --yes` to update the whole system (all installed Debian packages) in one command. Use `sudo aetheros-update --check` to only refresh the package lists and list available updates. The same actions are available in **AetherHub → Updates**.

Run `aetheros-upgrade` to fetch the latest AetherOS source from the `main` branch and build AetherHub and AetherOS Welcome locally with Cargo. See the command help for `--apps-only` and `--configs-only`.

---

## CI / Automated Publishing

- **Official Release (`release.yml`)** — open **Actions** → **Publish Official AetherOS Release**, choose `release_tag` (default `v2.2.0`), `release_title`, `editions` (`both`, `all`, `new`, one desktop or `installer`) and `architectures` (`amd64`, `arm64` or `both`).
- **Dev / Pre-release (`build-iso.yml`)** — run manually (choose an edition, architecture, build mode) or push a `v*` tag.
- **AetherOS 2.2 CI (`aetheros-2.2-ci.yml`)** — compiles all Rust apps, runs the installer engine tests, validates helpers/sudoers/desktop entries, checks that the PowerShell files are ASCII, parses the AetherDeploy scripts on Windows PowerShell and runs the AetherDeploy core tests on `windows-latest`.
- **QEMU + noVNC Test (`test-iso-novnc.yml`)** — build and boot any edition directly in QEMU over Tailscale + noVNC with an optional virtual disk.

---

## Creators

| <a href="https://github.com/LineXin"><img src="https://github.com/LineXin.png?size=80" width="80" alt="LineXin" /></a> | <a href="https://github.com/kilib1k"><img src="https://github.com/kilib1k.png?size=80" width="80" alt="kilib1k" /></a> |
| :---: | :---: |
| [**LineXin**](https://github.com/LineXin)<br><sub>Creator & Maintainer</sub> | [**kilib1k**](https://github.com/kilib1k)<br><sub>Developer</sub> |

---

*AetherOS is an independent project and is not affiliated with Debian.*
