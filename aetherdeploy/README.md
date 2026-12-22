# AetherDeploy

AetherDeploy installs AetherOS on a Windows computer without a USB stick. It is
a PowerShell + WPF graphical application with a Material 3 inspired dark theme
(rounded cards, pill buttons, tonal surfaces and the AetherOS accent colour).
It uses only components built into Windows 10/11 (PowerShell 5.1, WPF,
`diskpart`, `mountvol`, `bcdedit` and the `Storage` module). It does not need
.NET SDK, Python or extra downloads.

## Launch

Double-click `AetherDeploy.exe` (the compiled application). Windows asks for
Administrator rights through UAC and opens the graphical wizard; no console
window appears.

`AetherDeploy.cmd` (which runs `AetherDeploy.ps1` from an Administrator
PowerShell) is kept as the script version. Both versions share the same code.

## Wizard steps

1. **Welcome** - shows firmware mode, Secure Boot state, memory, the Windows
   disk and the number of detected disks.
2. **Image** - download an image from the latest GitHub release or select a
   local AetherOS ISO. The image is mounted read-only with Windows
   `Mount-DiskImage` and checked for AetherOS live files:
   `live/vmlinuz*`, `live/initrd.img*`, `live/filesystem.squashfs`,
   `EFI/BOOT/BOOTX64.EFI`, BIOS boot files and an AetherOS marker
   (volume label or `.disk/info`).
3. **Method** - choose one of two scenarios.
4. **Target / compatibility** - disk selection or compatibility report.
5. **Working** - progress bar and live log.
6. **Finish** - next steps and a **Restart computer** button.

## Downloading an image from GitHub

The **Image** step can download the image directly from the latest public
release of `LineXin/AetherOS-linux` on GitHub:

1. Choose a desktop in the **Download from GitHub release** card (XFCE, MATE,
   GNOME, Cinnamon, LXQt, i3, IceWM, Openbox, Fluxbox or the small Graphical
   Installer edition) and select **Download image**.
2. AetherDeploy reads the release data from the GitHub API and picks
   `AetherOS-<version>-amd64-<DESKTOP>.iso` (or its `.part-NN` files when the
   image is split for GitHub size limits).
3. The file is saved to `%USERPROFILE%\Downloads\AetherOS\`. Split parts are
   combined into one ISO and removed after the download.
4. When the release provides `SHA256SUMS`, the SHA256 of the downloaded image
   is checked and a mismatch stops the download with an error.
5. The downloaded ISO is selected and validated automatically, then the wizard
   continues to the method step.

The progress page shows the download percentage and the log. A
**Cancel download** button stops the download before any disk is touched.

## Scenario 1: additional disk (recommended)

Select a separate HDD or SSD. Disks that are the Windows system disk, contain
Windows (`\Windows\System32` or `\EFI\Microsoft`) or are flagged by Windows as
system/boot disks are excluded and the write function refuses them again.

After the user ticks the checkbox and types the exact text `ERASE DISK <N>`,
AetherDeploy runs `diskpart` (`select disk N`, `clean`) and writes the hybrid
AetherOS ISO byte-for-byte to the disk. Windows on the other disk is not
changed. The disk becomes a bootable AetherOS image with UEFI and Legacy BIOS
boot support (from the hybrid ISO).

Next steps shown in the GUI: restart, open the firmware boot menu (F12, F11,
Esc, F9, ...), start from the prepared disk, and complete the installation in
the AetherOS Graphical Installer.

Note: an ISO written raw to a disk is a live image. The installer can install
AetherOS to a different disk directly. Installing to the same disk that holds
the running live image requires the live system to run from RAM first (boot
option `toram`); this is a limit of live images, not a hidden feature.

## Scenario 2: main disk without USB (UEFI only, experimental)

This method does **not** shrink or format partitions. It keeps Windows and
adds a temporary boot path:

1. Checks that the computer booted in UEFI mode and the Windows system disk
   uses GPT with an EFI System Partition, and that the system drive has free
   space for the ISO copy plus 1 GB.
2. Copies the ISO to `C:\AetherOS\aetheros.iso`.
3. Mounts the EFI System Partition with `mountvol <letter>: /S`, copies the
   ISO's GRUB EFI loader (`EFI\BOOT\BOOTX64.EFI`, `grubx64.efi`) to
   `\EFI\AetherOS\`, copies the GRUB `x86_64-efi` modules and fonts to
   `\boot\grub\`, copies `.disk\info`, and writes `\boot\grub\grub.cfg`.
   The generated GRUB configuration searches for `C:\AetherOS\aetheros.iso`,
   mounts it with GRUB `loopback`, loads the real kernel and initrd file names
   found in the image, and adds the kernel parameters
   `boot=live ... findiso=/AetherOS/aetheros.iso aetheros.installer=1`.
   The last parameter makes AetherOS start the graphical installer
   automatically (`/usr/local/bin/aetheros-live-installer`).
4. Creates a separate Windows Boot Manager entry with
   `bcdedit /copy {bootmgr}`, adds it to the **end** of the firmware boot order
   and sets `{fwbootmgr} bootsequence` to that entry for the next boot only.
   After that one boot Windows Boot Manager is first again, so the computer
   does not return to the live installer on every restart. The GRUB menu also
   has a **Windows Boot Manager** fallback entry.
5. Saves the entry GUID and file locations to
   `%ProgramData%\AetherDeploy\state.json`.

After the reboot the AetherOS Graphical Installer starts. The user chooses the
target disk inside the installer and confirms the erase there; the installer
then installs AetherOS and its bootloader. On the first login of the installed
system, **AetherOS First Boot Setup** starts.

**Remove prepared boot environment** deletes the BCD entry and the files that
AetherDeploy added to the EFI System Partition. The ISO copy in `C:\AetherOS`
is left in place. Windows itself is not modified.

### Main-disk limits

- UEFI + GPT only. Legacy BIOS computers must use the additional-disk method.
- Secure Boot: the environment uses the Debian-signed shim and GRUB from the
  AetherOS ISO. If the firmware refuses the loader, disable Secure Boot in the
  firmware settings or use the additional-disk method.
- This scenario has not been tested on physical hardware yet. Test it in a
  virtual machine or on a computer with backups before relying on it.

## Safety rules

- No disk is formatted or written before the user ticks a confirmation
  checkbox and (for the additional disk) types `ERASE DISK <N>` exactly.
- The Windows system disk and disks with Windows are never offered as an
  additional target and are rejected again in the write function.
- The effective write size is compared with the ISO size; an incomplete write
  reports an error.
- Cancellation is available before the irreversible operation starts
  (**Back**, **Close**). During the raw write the window warns that closing is
  blocked until the write ends.
- A failed operation shows the log, returns to the options page with the
  confirmation reset, and does not hide the error.

## Files

- `AetherDeploy.exe` - compiled 64-bit Windows application (built in CI with
  PS2EXE from the two scripts below).
- `AetherDeploy.ps1` - WPF wizard and worker mode.
- `AetherDeploy.cmd` - launcher for the script version.
- `lib/AetherDeploy.Core.ps1` - testable logic: ISO inspection, disk
  classification, compatibility checks, GRUB config generation, raw ISO write,
  UEFI boot environment setup and removal.
- `build-exe.ps1` - bundles the scripts and builds `AetherDeploy.exe` with
  PS2EXE from the PowerShell Gallery.
- `tests/Test-AetherDeploy.ps1` - non-destructive tests of the core logic,
  including the GitHub release download plan and checksum lookup.

All PowerShell files are ASCII so Windows PowerShell 5.1 reads them correctly.

## Verification status

- The PowerShell files are parsed on Windows PowerShell in CI.
- `tests/Test-AetherDeploy.ps1` runs in CI on `windows-latest` with Windows
  PowerShell and checks confirmation text, ISO inspection (synthetic folder),
  GRUB config generation, compatibility decisions (system disk, small disk,
  Legacy BIOS, low free space, non-AetherOS image), the download plan for
  single and split release assets and the SHA256SUMS lookup.
- The download itself and the WPF window have not been run in CI; the XAML is
  only checked as well-formed XML by the developer tooling, so the Material 3
  layout and a real GitHub download must be checked on Windows.
- `build-exe.ps1` builds `AetherDeploy.exe` in CI on `windows-latest`; the
  build checks that the bundled script parses and that the executable exists.
  Launching the executable, the WPF window and worker mode in the `.exe`
  version have not been run in CI (no interactive desktop there).
- Real disk writes, `diskpart`, `bcdedit`, `mountvol` and the boot into the
  prepared environment have **not** been run in CI (no physical disk or
  firmware there) and must be tested on a spare computer or a virtual machine.
