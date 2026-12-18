# AetherOS Linux

A Debian-based Linux distribution featuring a custom system identity, **XFCE**, **GNOME**, and **i3** desktop editions, Fastfetch branding, custom wallpapers, and **AetherHub** — a native GTK4 settings center.

---

## Highlights

- **Custom Identity** — Branded `os-release`, `lsb-release`, custom GRUB theme, Plymouth boot splash, `/etc/issue`, and `aetheros` hostname integrated directly into the live squashfs root.
- **XFCE, GNOME & i3 Editions** — Pre-configured XFCE, GNOME (with AppIndicator, Dash2Dock Lite, and Blur My Shell), and i3 tiling desktop editions.
- **AetherHub (GTK4)** — Native Rust/GTK4 settings and system control center (`aetherhub`) included in the GNOME edition.
- **Aether Installer** — Native Rust + GTK4 installer with a Material 3 Expressive interface, Clean Install, Dual Boot, and Manual partitioning modes.
- **Laptop Hardware Support** — Built-in Intel/Realtek/Atheros/Broadcom Wi-Fi & Bluetooth firmware, Intel SOF/SST audio, and power management tools.
- **Automated CI Releases** — GitHub Actions builds AMD64 and ARM64 Live ISOs for XFCE, GNOME, i3, IceWM, MATE, Cinnamon, LXQt, Openbox and Fluxbox, publishes direct `.iso` files (splitting into `.part-*` only when an image exceeds 1,900 MiB), and generates `SHA256SUMS`.

---

## Repository Layout

| Path | Purpose |
| :--- | :--- |
| `aetherhub/` | Native GTK4/Rust settings center (`aetherhub` v0.4.0, GNOME edition) |
| `config/includes.chroot/` | Files overlaid onto the live root filesystem (`/etc`, `/usr/share/aetheros`, `/usr/local/bin`, etc.) |
| `config/hooks/live/` | Chroot hooks executed during ISO build (`0100-aetheros-branding`, `0200-aetheros-defaults`, `0300-aetheros-trim`) |
| `config/packages/` | Package lists for `common` (amd64), `common.arm64`, `xfce`, `gnome`, `i3`, `icewm`, `mate`, `cinnamon`, `lxqt`, `openbox`, `fluxbox` and `aetherhub` |
| `scripts/build.sh` | Builds `aetherhub` (for GNOME), runs `live-build` (`lb config` / `lb build`) for `xfce`, `gnome`, `i3`, `icewm`, `mate`, `cinnamon`, `lxqt`, `openbox` or `fluxbox` on `amd64` or `arm64`, and outputs `.iso` (or splits if >= 1,900 MiB) |
| `scripts/repack-latest.sh` | Fast-repacks the latest release ISO with updated `includes.chroot`, packages, and hooks |
| `scripts/prepare-live-build.sh` | Sets executable permissions (`0755`) on chroot/binary hooks and `/usr/local` binaries |
| `scripts/join-release-iso.sh` | Reconstructs a full `.iso` from split `.iso.part-*` files when present |
| `.github/workflows/` | CI workflows for building/publishing Releases (`release.yml`, `build-iso.yml`) and live QEMU + noVNC testing (`test-iso-novnc.yml`) |

---

## Downloading a Release ISO

1. Download `AetherOS-2.1.0-<ARCH>-<EDITION>.iso` (`ARCH` is `amd64` or `arm64`; `EDITION` is `XFCE`, `GNOME`, `i3`, `ICEWM`, `MATE`, `CINNAMON`, `LXQT`, `OPENBOX` or `FLUXBOX`) and `SHA256SUMS` from the [Releases](../../releases) page.
2. Verify the checksum:

```bash
sha256sum --ignore-missing -c SHA256SUMS
```

*(If an edition exceeds 1,900 MiB and is split into `.iso.part-*` files, reconstruct it first with `cat AetherOS-2.0.0-<ARCH>-<EDITION>.iso.part-* > AetherOS-2.0.0-<ARCH>-<EDITION>.iso` or `bash scripts/join-release-iso.sh`.)*

3. The ARM64 editions boot via UEFI only. Use a UEFI-capable arm64 board or VM (for example QEMU `-machine virt` with EDK2 firmware). AMD64 editions support both BIOS and UEFI.

---

## Building Locally

Requires a Debian/Ubuntu environment (native or WSL) with `live-build`, `debootstrap`, `squashfs-tools`, `xorriso`, `cargo` (for GNOME/AetherHub), and `sudo` access. Build ARM64 editions on an ARM64 host (the CI uses native `ubuntu-24.04-arm` runners); cross-building from amd64 only works for the base system because the Rust applications must be compiled for the target architecture:

```bash
# Build XFCE edition (default, amd64)
bash scripts/build.sh xfce

# Build GNOME edition
bash scripts/build.sh gnome

# Build i3 edition
bash scripts/build.sh i3

# Build an ARM64 edition on an ARM64 host
AETHEROS_ARCH=arm64 bash scripts/build.sh xfce
```

The resulting `.iso` (or split parts) and `SHA256SUMS` will be written to `output/` as `AetherOS-2.1.0-<ARCH>-<EDITION>.iso`.

---

## Updating an installed system

Run `sudo aetheros-update --yes` to update the whole system (all installed Debian packages) in one command. Use `sudo aetheros-update --check` to only refresh the package lists and list available updates. The same actions are available in **AetherHub → Updates** with the **Check for Updates** and **Update System** buttons.

Run `aetheros-upgrade` to fetch the latest AetherOS source from the `main` branch and build AetherHub and AetherOS Welcome locally with Cargo. It uses `sudo` only when installing files. Configuration changes are listed separately and are applied only after interactive confirmation; replaced files are saved under `/var/backups/aetheros-upgrade/`.

Use `aetheros-upgrade --apps-only` to update applications without touching configuration, or `aetheros-upgrade --configs-only` to review and apply configuration updates without building applications. The command updates AetherOS-provided files only; it does not upgrade Debian packages or the operating system.

---

## CI / Automated Publishing

- **Official Release (`release.yml`)**: Open **Actions** → **Publish Official AetherOS Release**, choose `release_tag`, `release_title`, `editions` (`both`, `all`, `new` or one desktop), and `architectures` (`amd64`, `arm64`, or `both`) to publish a full GitHub Release. ARM64 jobs run on native `ubuntu-24.04-arm` runners.
- **Dev / Pre-release (`build-iso.yml`)**: Run manually (choose an edition and architecture) or push a `v*` tag to build and publish a pre-release.
- **QEMU + noVNC Test (`test-iso-novnc.yml`)**: Build and boot any edition directly in QEMU over Tailscale + noVNC with an optional virtual disk for testing installation.

---

## Creators

| <a href="https://github.com/LineXin"><img src="https://github.com/LineXin.png?size=80" width="80" alt="LineXin" /></a> | <a href="https://github.com/kilib1k"><img src="https://github.com/kilib1k.png?size=80" width="80" alt="kilib1k" /></a> |
| :---: | :---: |
| [**LineXin**](https://github.com/LineXin)<br><sub>Creator & Maintainer</sub> | [**kilib1k**](https://github.com/kilib1k)<br><sub>Developer</sub> |

---

*AetherOS is an independent project and is not affiliated with Debian.*
