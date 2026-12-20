# AetherStore Beta

AetherStore is the native GTK4 application store for AetherOS, written in Rust.
The beta uses the real Debian package manager (APT and dpkg) and the
repositories already configured on the system. It does not add its own
repositories and does not claim packages that are not present in APT.

## Features

- **Catalog** — packages are read from `apt-cache dumpavail`, filtered to
  application sections and grouped into categories (Internet, Graphics, Office,
  Development, Sound & Video, Games, System, Utilities, Accessibility, Science
  & Education). Libraries, `-dev`, debug and documentation packages are hidden.
- **Search** — filters the catalog by package name, summary or section.
- **Details** — shows version, section, installed version, download size and
  the full package description from the APT metadata.
- **Install and remove** — runs `aetherstore-ctl install` / `remove`, which
  validate the package name against `apt-cache` or `dpkg-query` and then run
  `apt-get`.
- **Installed** — lists the installed applications that appear in the catalog.
- **Updates** — lists upgrades calculated by `apt-get -s upgrade`, with a
  per-package **Upgrade** button and **Upgrade All**. **Refresh Lists** runs
  `apt-get update`.

## How the catalog is limited

AetherOS 2.2 does not configure AetherOS-specific APT repositories. The
catalog therefore shows Debian packages from the repositories in
`/etc/apt/sources.list` (for example `deb.debian.org`), plus any other
repository the user adds. The catalog is empty until the APT lists exist; use
**Refresh Lists** or `sudo apt-get update` when needed.

## Privileges

The GUI calls `sudo -n /usr/local/sbin/aetherstore-ctl ...`. The sudoers file
`/etc/sudoers.d/aetherstore` allows only this helper. The helper rejects
unknown actions, invalid package names and packages that are not available or
not installed. It never accepts shell commands.

## Build

```sh
# Build dependencies (Debian 13 / Ubuntu 24.04)
sudo apt install cargo rustc pkg-config libgtk-4-dev

cargo build --release
```

The ISO build installs `/usr/local/bin/aetherstore`. The helper,
desktop entry, icon and sudoers file are shipped through
`config/includes.chroot/`.

## Known limits (beta)

- AetherStore does not show screenshots, ratings or user reviews.
- Installation output is shown as text; there is no per-download progress bar.
- APT locks are not queued. If another package manager is running, the
  operation fails with the APT error message.
- The beta has been compile-checked and its helper has been syntax-checked.
  It has not been run on a live desktop session with real package installs
  yet.
