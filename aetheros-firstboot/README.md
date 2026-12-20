# AetherOS First Boot Setup

A native GTK4 wizard that finishes the setup of a new AetherOS installation.

## Pages

1. **Welcome**
2. **Language** — UTF-8 locales from `/usr/share/i18n/SUPPORTED`.
3. **Region** — countries from `/usr/share/zoneinfo/iso3166.tab` and
   `/usr/share/zoneinfo/zone.tab`.
4. **Time zone** — time zones of the selected region.
5. **Keyboard layout** — layouts from the XKB rules (`base.lst` / `evdev.lst`).
6. **Account** — create or update a user account, set/change the password and
   choose whether the account belongs to the `sudo` group.
7. **Internet** — shows NetworkManager interfaces, connects to Wi-Fi with
   `nmcli` and tests internet access.
8. **Desktop session** — selects one of the sessions installed in
   `/usr/share/xsessions` and saves it to AccountsService.
9. **Finish** — applies the settings and offers to restart the computer.

## How it runs

- `/etc/xdg/autostart/aetheros-firstboot.desktop` starts
  `/usr/local/bin/aetheros-firstboot --autostart` on a new installation.
- The wizard exits immediately on the live media (`/run/live/medium`) and after
  a completed setup (`/var/lib/aetheros/firstboot-done`).
- All changes go through `/usr/local/sbin/aetheros-firstboot-ctl`. The sudoers
  file `/etc/sudoers.d/aetheros-firstboot` allows only that helper. The helper
  validates every value (locale against SUPPORTED, time zone against
  `/usr/share/zoneinfo`, keyboard layout against the XKB rules, username and
  password format, session file presence) before it changes system files.
- The password is sent to the helper on standard input, not in process
  arguments. The Wi-Fi password is passed to `nmcli` as an argument because
  `nmcli` has no stdin password input; it can appear briefly in the process
  list while the connection is being established.

## Build

```sh
# Build dependencies (Debian 13 / Ubuntu 24.04)
sudo apt install cargo rustc pkg-config libgtk-4-dev

cargo build --release
```

The ISO build installs `/usr/local/bin/aetheros-firstboot`. The helper,
desktop entry and autostart entry live in `config/includes.chroot/`.

## Known limits

- The desktop-session choice writes the `XSession` key used by AccountsService
  (GDM and other display managers that read it). Display managers that keep
  their own session selection keep their behavior; the choice is applied on the
  next login where supported.
- First Boot Setup runs in the user session. On systems without NetworkManager
  the Internet page reports that Wi-Fi setup is unavailable.
- The wizard has been compile-checked and the helper has been syntax-checked.
  It has not yet been exercised on a freshly installed machine.
