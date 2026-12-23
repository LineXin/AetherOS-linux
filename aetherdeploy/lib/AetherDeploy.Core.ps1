#requires -Version 5.1
<#
    AetherDeploy core logic.
    Pure functions are kept here so they can be tested without touching disks.
    All text in this file is ASCII so Windows PowerShell 5.1 reads it correctly.
#>

Set-StrictMode -Version Latest

function Test-AetherDeployAdministrator {
    $identity = [Security.Principal.WindowsIdentity]::GetCurrent()
    $principal = New-Object Security.Principal.WindowsPrincipal($identity)
    return $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
}

function Get-AetherDeployIsoInfoFromRoot {
    param(
        [Parameter(Mandatory = $true)][string]$Root,
        [string]$VolumeLabel = "",
        [string]$IsoPath = "",
        [long]$SizeBytes = 0
    )
    $result = [ordered]@{
        IsAetherOS  = $false
        VolumeLabel = $VolumeLabel
        KernelFile  = ""
        InitrdFile  = ""
        HasKernel   = $false
        HasInitrd   = $false
        HasSquashfs = $false
        HasBios     = $false
        HasUefiX64  = $false
        HasUefiArm64 = $false
        IsoPath     = $IsoPath
        SizeBytes   = $SizeBytes
        Errors      = @()
    }
    $rootPath = $Root.TrimEnd('\') + '\'
    if (-not (Test-Path -LiteralPath $rootPath)) {
        $result.Errors += "The image root was not found."
        return [pscustomobject]$result
    }
    $liveDir = Join-Path $rootPath "live"
    if (Test-Path -LiteralPath $liveDir) {
        $kernel = Get-ChildItem -LiteralPath $liveDir -File -Filter "vmlinuz*" -ErrorAction SilentlyContinue | Sort-Object Name | Select-Object -First 1
        $initrd = Get-ChildItem -LiteralPath $liveDir -File -Filter "initrd.img*" -ErrorAction SilentlyContinue | Sort-Object Name | Select-Object -First 1
        if ($kernel) { $result.HasKernel = $true; $result.KernelFile = $kernel.Name }
        if ($initrd) { $result.HasInitrd = $true; $result.InitrdFile = $initrd.Name }
        if (Test-Path -LiteralPath (Join-Path $liveDir "filesystem.squashfs")) {
            $result.HasSquashfs = $true
        }
    }
    $result.HasUefiX64 = Test-Path -LiteralPath (Join-Path $rootPath "EFI\BOOT\BOOTX64.EFI")
    $result.HasUefiArm64 = Test-Path -LiteralPath (Join-Path $rootPath "EFI\BOOT\BOOTAA64.EFI")
    $result.HasBios = (Test-Path -LiteralPath (Join-Path $rootPath "isolinux\isolinux.cfg")) -or
                      (Test-Path -LiteralPath (Join-Path $rootPath "syslinux\syslinux.cfg")) -or
                      (Test-Path -LiteralPath (Join-Path $rootPath "boot\grub\i386-pc"))

    $marker = $false
    if ($VolumeLabel -and $VolumeLabel.ToUpperInvariant().Contains("AETHEROS")) { $marker = $true }
    $diskInfo = Join-Path $rootPath ".disk\info"
    if (Test-Path -LiteralPath $diskInfo) {
        $text = Get-Content -LiteralPath $diskInfo -Raw -ErrorAction SilentlyContinue
        if ($text -and ($text -match "AetherOS")) { $marker = $true }
    }
    if (-not $marker) { $result.Errors += "The image does not identify itself as AetherOS." }
    if (-not ($result.HasKernel -and $result.HasInitrd -and $result.HasSquashfs)) {
        $result.Errors += "The image is missing the live kernel, initrd or filesystem.squashfs."
    }
    $result.IsAetherOS = $marker -and $result.HasKernel -and $result.HasInitrd -and $result.HasSquashfs
    return [pscustomobject]$result
}

function Get-AetherDeployIsoInfo {
    param([Parameter(Mandatory = $true)][string]$IsoPath)
    if (-not (Test-Path -LiteralPath $IsoPath -PathType Leaf)) {
        throw "ISO file not found: $IsoPath"
    }
    $fullPath = (Resolve-Path -LiteralPath $IsoPath).Path
    $sizeBytes = (Get-Item -LiteralPath $fullPath).Length
    $image = $null
    try {
        $image = Mount-DiskImage -ImagePath $fullPath -Access ReadOnly -PassThru -ErrorAction Stop
        Start-Sleep -Seconds 2
        $volume = $image | Get-Volume -ErrorAction Stop
        if (-not $volume -or -not $volume.DriveLetter) {
            throw "Windows did not assign a drive letter to the mounted ISO."
        }
        $label = ""
        if ($volume.PSObject.Properties.Name -contains "FileSystemLabel") { $label = [string]$volume.FileSystemLabel }
        $root = ([string]$volume.DriveLetter) + ":\"
        return (Get-AetherDeployIsoInfoFromRoot -Root $root -VolumeLabel $label -IsoPath $fullPath -SizeBytes $sizeBytes)
    }
    finally {
        if ($image) {
            Dismount-DiskImage -ImagePath $fullPath -ErrorAction SilentlyContinue | Out-Null
        }
    }
}

function Get-AetherDeployDisks {
    $result = @()
    if (-not (Get-Command Get-Disk -ErrorAction SilentlyContinue)) { return $result }
    $systemDrive = ([string]$env:SystemDrive).TrimEnd(':').ToUpperInvariant()
    try { $disks = @(Get-Disk | Sort-Object Number) } catch { return $result }
    foreach ($disk in $disks) {
        $isSystem = [bool]$disk.IsSystem -or [bool]$disk.IsBoot
        $hasWindows = $false
        $volumes = @()
        try { $partitions = @(Get-Partition -DiskNumber $disk.Number -ErrorAction SilentlyContinue) } catch { $partitions = @() }
        foreach ($part in $partitions) {
            $letter = ""
            if ($part.DriveLetter) { $letter = ([string]$part.DriveLetter).TrimEnd(':').ToUpperInvariant() }
            if ($letter -and $letter -eq $systemDrive) { $isSystem = $true }
            if ($letter) { $volumes += ($letter + ":") }
            if ($letter) {
                if (Test-Path -LiteralPath ($letter + ":\Windows\System32")) { $hasWindows = $true; $isSystem = $true }
                if (Test-Path -LiteralPath ($letter + ":\EFI\Microsoft")) { $hasWindows = $true; $isSystem = $true }
            }
        }
        if ($disk.PartitionStyle -eq "RAW") { $volumes = @() }
        $result += [pscustomobject]@{
            Number         = [int]$disk.Number
            FriendlyName   = [string]$disk.FriendlyName
            SizeGB         = [math]::Round([double]$disk.Size / 1GB, 1)
            BusType        = [string]$disk.BusType
            PartitionStyle = [string]$disk.PartitionStyle
            IsSystem       = $isSystem
            HasWindows     = $hasWindows
            Volumes        = $volumes
        }
    }
    return $result
}

function Get-AetherDeployHardware {
    $firmware = "Legacy"
    try {
        $bcd = & "$env:SystemRoot\System32\bcdedit.exe" /enum "{current}" 2>$null | Out-String
        if ($bcd -match "winload\.efi") { $firmware = "UEFI" }
        elseif ($bcd -match "winload\.exe") { $firmware = "Legacy" }
    } catch { $firmware = "Legacy" }
    $isUefi = ($firmware -eq "UEFI")

    $secureBoot = $false
    $secureBootKnown = $false
    if ($isUefi) {
        try {
            $secureBoot = [bool](Confirm-SecureBootUEFI -ErrorAction Stop)
            $secureBootKnown = $true
        } catch { $secureBootKnown = $false }
    }

    $ramGB = 0.0
    try {
        $computer = Get-CimInstance Win32_ComputerSystem -ErrorAction Stop
        $ramGB = [math]::Round([double]$computer.TotalPhysicalMemory / 1GB, 1)
    } catch { $ramGB = 0.0 }

    $systemName = ""
    $isGptSystemDisk = $false
    $systemDiskNumber = -1
    $disks = @(Get-AetherDeployDisks)
    foreach ($disk in $disks) {
        if ($disk.IsSystem) {
            $systemDiskNumber = $disk.Number
            $systemName = "Disk {0}: {1} ({2} GB, {3})" -f $disk.Number, $disk.FriendlyName, $disk.SizeGB, $disk.PartitionStyle
            if ($disk.PartitionStyle -eq "GPT") { $isGptSystemDisk = $true }
        }
    }
    $freeSpaceGB = 0.0
    try {
        $drive = New-Object System.IO.DriveInfo($env:SystemDrive)
        $freeSpaceGB = [math]::Round([double]$drive.AvailableFreeSpace / 1GB, 1)
    } catch { $freeSpaceGB = 0.0 }

    return [pscustomobject]@{
        Firmware           = $firmware
        IsUefi             = $isUefi
        SecureBoot         = $secureBoot
        SecureBootKnown    = $secureBootKnown
        RamGB              = $ramGB
        OSArch64           = [bool][Environment]::Is64BitOperatingSystem
        IsAdministrator    = [bool](Test-AetherDeployAdministrator)
        SystemDiskNumber   = $systemDiskNumber
        SystemDiskSummary  = $systemName
        SystemDiskIsGpt    = $isGptSystemDisk
        SystemDriveFreeGB  = $freeSpaceGB
        Disks              = $disks
    }
}

function Test-AetherDeployCompatibility {
    param(
        [Parameter(Mandatory = $true)]$Hardware,
        [Parameter(Mandatory = $true)]$Iso,
        [Parameter(Mandatory = $true)][ValidateSet("AdditionalDisk", "MainDisk")][string]$Mode,
        [int]$TargetDisk = -1
    )
    $checks = @()

    if ($Hardware.IsAdministrator) {
        $checks += [pscustomobject]@{ Name = "Administrator"; Status = "OK"; Detail = "AetherDeploy is running as Administrator." }
    } else {
        $checks += [pscustomobject]@{ Name = "Administrator"; Status = "Error"; Detail = "AetherDeploy needs Administrator privileges. Close it and start it from AetherDeploy.cmd." }
    }
    if ($Hardware.OSArch64) {
        $checks += [pscustomobject]@{ Name = "Windows architecture"; Status = "OK"; Detail = "64-bit Windows detected." }
    } else {
        $checks += [pscustomobject]@{ Name = "Windows architecture"; Status = "Error"; Detail = "AetherOS amd64 images require 64-bit Windows." }
    }
    $checks += [pscustomobject]@{ Name = "Firmware"; Status = "OK"; Detail = ("{0} firmware detected." -f $Hardware.Firmware) }
    if ($Hardware.IsUefi -and $Hardware.SecureBootKnown -and $Hardware.SecureBoot) {
        $checks += [pscustomobject]@{ Name = "Secure Boot"; Status = "Warning"; Detail = "Secure Boot is enabled. The prepared boot environment uses the Debian-signed shim from the ISO. If the firmware refuses it, disable Secure Boot or use the additional-disk method." }
    } elseif ($Hardware.IsUefi -and $Hardware.SecureBootKnown) {
        $checks += [pscustomobject]@{ Name = "Secure Boot"; Status = "OK"; Detail = "Secure Boot is disabled." }
    } elseif ($Hardware.IsUefi) {
        $checks += [pscustomobject]@{ Name = "Secure Boot"; Status = "Warning"; Detail = "The Secure Boot state could not be read." }
    }
    if ($Hardware.RamGB -ge 4) {
        $checks += [pscustomobject]@{ Name = "Memory"; Status = "OK"; Detail = ("{0} GB of RAM detected." -f $Hardware.RamGB) }
    } else {
        $checks += [pscustomobject]@{ Name = "Memory"; Status = "Warning"; Detail = ("{0} GB of RAM detected. The live environment may be slow; 4 GB or more is recommended." -f $Hardware.RamGB) }
    }

    if ($Iso.IsAetherOS) {
        $checks += [pscustomobject]@{ Name = "AetherOS image"; Status = "OK"; Detail = ("AetherOS live image detected (kernel {0}, initrd {1})." -f $Iso.KernelFile, $Iso.InitrdFile) }
    } else {
        $detail = "The selected file is not a valid AetherOS live image."
        if ($Iso.Errors -and $Iso.Errors.Count -gt 0) { $detail = $detail + " " + ($Iso.Errors -join " ") }
        $checks += [pscustomobject]@{ Name = "AetherOS image"; Status = "Error"; Detail = $detail }
    }

    if ($Hardware.IsUefi) {
        if ($Iso.HasUefiX64) {
            $checks += [pscustomobject]@{ Name = "UEFI boot files"; Status = "OK"; Detail = "The image contains EFI\BOOT\BOOTX64.EFI." }
        } else {
            $checks += [pscustomobject]@{ Name = "UEFI boot files"; Status = "Error"; Detail = "The image does not contain EFI\BOOT\BOOTX64.EFI. It cannot boot on this UEFI computer." }
        }
    } else {
        if ($Iso.HasBios) {
            $checks += [pscustomobject]@{ Name = "Legacy BIOS boot files"; Status = "OK"; Detail = "The image contains a Legacy BIOS bootloader." }
        } else {
            $checks += [pscustomobject]@{ Name = "Legacy BIOS boot files"; Status = "Error"; Detail = "The image does not contain a Legacy BIOS bootloader (isolinux/syslinux/GRUB i386-pc)." }
        }
    }

    if ($Mode -eq "AdditionalDisk") {
        # TargetDisk -1 means the user has not selected a disk yet (step 2).
        if ($TargetDisk -ge 0) {
            $target = $null
            if ($Hardware.Disks) {
                $target = $Hardware.Disks | Where-Object { $_.Number -eq $TargetDisk } | Select-Object -First 1
            }
            if ($null -eq $target) {
                $checks += [pscustomobject]@{ Name = "Target disk"; Status = "Error"; Detail = "The selected disk was not found. Refresh the disk list." }
            } elseif ($target.IsSystem -or $target.HasWindows) {
                $checks += [pscustomobject]@{ Name = "Target disk"; Status = "Error"; Detail = "Disk $TargetDisk holds Windows or the running system. AetherDeploy refuses to write to it." }
            } elseif ($target.SizeGB -lt 16) {
                $checks += [pscustomobject]@{ Name = "Target disk"; Status = "Error"; Detail = ("Disk {0} is only {1} GB. The AetherOS image needs at least 16 GB (32 GB or more is recommended)." -f $TargetDisk, $target.SizeGB) }
            } else {
                $checks += [pscustomobject]@{ Name = "Target disk"; Status = "OK"; Detail = ("Disk {0}: {1} ({2} GB, {3}). Windows is not on this disk." -f $TargetDisk, $target.FriendlyName, $target.SizeGB, $target.BusType) }
            }
        }
    } else {
        if (-not $Hardware.IsUefi) {
            $checks += [pscustomobject]@{ Name = "Main-disk method"; Status = "Error"; Detail = "Main-disk preparation needs UEFI firmware. On Legacy BIOS use the additional-disk method." }
        } elseif (-not $Hardware.SystemDiskIsGpt) {
            $checks += [pscustomobject]@{ Name = "Main-disk method"; Status = "Error"; Detail = "The Windows system disk does not use GPT. Main-disk preparation needs a GPT system disk with an EFI System Partition." }
        } else {
            $checks += [pscustomobject]@{ Name = "Main-disk method"; Status = "OK"; Detail = "UEFI + GPT system disk detected. AetherDeploy will keep Windows and add a separate boot entry." }
        }
        $isoGB = 0.0
        if ($Iso.SizeBytes -and [long]$Iso.SizeBytes -gt 0) {
            $isoGB = [math]::Round([double]$Iso.SizeBytes / 1GB, 2)
        }
        $needed = [math]::Round($isoGB + 1.0, 2)
        if ($Hardware.SystemDriveFreeGB -ge $needed) {
            $checks += [pscustomobject]@{ Name = "Free space on system drive"; Status = "OK"; Detail = ("{0} GB free; the image copy needs about {1} GB." -f $Hardware.SystemDriveFreeGB, $needed) }
        } else {
            $checks += [pscustomobject]@{ Name = "Free space on system drive"; Status = "Error"; Detail = ("Only {0} GB free on {1}. The image copy needs about {2} GB." -f $Hardware.SystemDriveFreeGB, $env:SystemDrive, $needed) }
        }
    }
    return $checks
}

function Test-AetherDeployChecksPassed {
    param([Parameter(Mandatory = $true)]$Checks)
    foreach ($check in @($Checks)) {
        if ($check.Status -eq "Error") { return $false }
    }
    return $true
}

function New-AetherDeployGrubCfg {
    param(
        [Parameter(Mandatory = $true)][string]$IsoRelativePath,
        [Parameter(Mandatory = $true)][string]$KernelPath,
        [Parameter(Mandatory = $true)][string]$InitrdPath,
        [string]$Title = "AetherOS Graphical Installer"
    )
    $isoRel = $IsoRelativePath.Replace('\', '/').TrimStart('/')
    $kernel = $KernelPath.Replace('\', '/')
    if (-not $kernel.StartsWith('/')) { $kernel = '/' + $kernel }
    $initrd = $InitrdPath.Replace('\', '/')
    if (-not $initrd.StartsWith('/')) { $initrd = '/' + $initrd }
    $template = @'
set default=0
set timeout=8
set pager=1

insmod part_gpt
insmod part_msdos
insmod ntfs
insmod fat
insmod ext2
insmod loopback
insmod iso9660
insmod linux
insmod search
insmod chain
insmod all_video

menuentry '@@TITLE@@' --class linux {
    search --no-floppy --set=root --file /@@ISO@@
    set isofile="/@@ISO@@"
    loopback loop $isofile
    linux (loop)@@KERNEL@@ boot=live components username=aetheros user-fullname=AetherOS hostname=aetheros quiet splash findiso=$isofile aetheros.installer=1
    initrd (loop)@@INITRD@@
}

menuentry 'Windows Boot Manager' --class windows {
    search --no-floppy --set=root --file /EFI/Microsoft/Boot/bootmgfw.efi
    chainloader /EFI/Microsoft/Boot/bootmgfw.efi
}

menuentry 'Reboot' --class reboot {
    reboot
}

menuentry 'Shutdown' --class shutdown {
    halt
}
'@
    $titleEscaped = $Title.Replace("'", "")
    return $template.Replace("@@TITLE@@", $titleEscaped).Replace("@@ISO@@", $isoRel).Replace("@@KERNEL@@", $kernel).Replace("@@INITRD@@", $initrd)
}

function Initialize-AetherDeployRawDiskWriter {
    if ("AetherDeploy.RawDiskWriter" -as [type]) { return }
    $code = @'
using System;
using System.ComponentModel;
using System.IO;
using System.Runtime.InteropServices;
using Microsoft.Win32.SafeHandles;

namespace AetherDeploy {
    public static class RawDiskWriter {
        [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        private static extern SafeFileHandle CreateFileW(string lpFileName, uint dwDesiredAccess, uint dwShareMode, IntPtr lpSecurityAttributes, uint dwCreationDisposition, uint dwFlagsAndAttributes, IntPtr hTemplateFile);

        [DllImport("kernel32.dll", SetLastError = true)]
        private static extern bool WriteFile(SafeFileHandle hFile, IntPtr lpBuffer, uint nNumberOfBytesToWrite, out uint lpNumberOfBytesWritten, IntPtr lpOverlapped);

        [DllImport("kernel32.dll", SetLastError = true)]
        private static extern bool FlushFileBuffers(SafeFileHandle hFile);

        [DllImport("kernel32.dll", SetLastError = true)]
        private static extern bool DeviceIoControl(SafeFileHandle hDevice, uint dwIoControlCode, IntPtr lpInBuffer, uint nInBufferSize, IntPtr lpOutBuffer, uint nOutBufferSize, out uint lpBytesReturned, IntPtr lpOverlapped);

        private const uint GENERIC_WRITE = 0x40000000;
        private const uint FILE_SHARE_READ = 0x00000001;
        private const uint FILE_SHARE_WRITE = 0x00000002;
        private const uint OPEN_EXISTING = 3;
        private const uint FILE_FLAG_NO_BUFFERING = 0x20000000;
        private const uint FILE_FLAG_WRITE_THROUGH = 0x80000000;
        private const uint FSCTL_LOCK_VOLUME = 0x00090018;
        private const uint FSCTL_DISMOUNT_VOLUME = 0x00090020;
        private const uint IOCTL_DISK_UPDATE_PROPERTIES = 0x00070160;
        private const int ChunkSize = 4 * 1024 * 1024;
        private const int Alignment = 4096;

        public static long WriteImage(string devicePath, string isoPath, Action<long, long> onProgress) {
            long total = new FileInfo(isoPath).Length;
            if (total <= 0) { throw new IOException("The image file is empty."); }
            using (SafeFileHandle handle = CreateFileW(devicePath, GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE, IntPtr.Zero, OPEN_EXISTING, FILE_FLAG_NO_BUFFERING | FILE_FLAG_WRITE_THROUGH, IntPtr.Zero)) {
                if (handle.IsInvalid) {
                    int err = Marshal.GetLastWin32Error();
                    throw new Win32Exception(err, "Could not open " + devicePath + " for writing (Win32 error " + err + "). Run AetherDeploy as administrator.");
                }
                uint returned;
                DeviceIoControl(handle, FSCTL_LOCK_VOLUME, IntPtr.Zero, 0, IntPtr.Zero, 0, out returned, IntPtr.Zero);
                DeviceIoControl(handle, FSCTL_DISMOUNT_VOLUME, IntPtr.Zero, 0, IntPtr.Zero, 0, out returned, IntPtr.Zero);

                byte[] buffer = new byte[ChunkSize];
                long written = 0;
                using (FileStream source = new FileStream(isoPath, FileMode.Open, FileAccess.Read, FileShare.Read, ChunkSize, FileOptions.SequentialScan)) {
                    while (written < total) {
                        int want = (int)Math.Min((long)ChunkSize, total - written);
                        int filled = 0;
                        while (filled < want) {
                            int read = source.Read(buffer, filled, want - filled);
                            if (read <= 0) { break; }
                            filled += read;
                        }
                        if (filled <= 0) { break; }
                        int count = filled;
                        if (written + filled >= total) {
                            count = ((filled + Alignment - 1) / Alignment) * Alignment;
                            for (int i = filled; i < count; i++) { buffer[i] = 0; }
                        }
                        WriteAll(handle, buffer, count, written);
                        written += filled;
                        if (onProgress != null) { onProgress(written, total); }
                    }
                }
                if (written != total) {
                    throw new IOException("Only " + written + " of " + total + " bytes were written to " + devicePath + ".");
                }
                FlushFileBuffers(handle);
                DeviceIoControl(handle, IOCTL_DISK_UPDATE_PROPERTIES, IntPtr.Zero, 0, IntPtr.Zero, 0, out returned, IntPtr.Zero);
                return written;
            }
        }

        private static void WriteAll(SafeFileHandle handle, byte[] buffer, int count, long imageOffset) {
            GCHandle pin = GCHandle.Alloc(buffer, GCHandleType.Pinned);
            try {
                IntPtr basePtr = pin.AddrOfPinnedObject();
                int offset = 0;
                while (offset < count) {
                    uint done;
                    if (!WriteFile(handle, new IntPtr(basePtr.ToInt64() + offset), (uint)(count - offset), out done, IntPtr.Zero)) {
                        int err = Marshal.GetLastWin32Error();
                        throw new Win32Exception(err, "Write failed at byte " + (imageOffset + offset) + " (Win32 error " + err + ").");
                    }
                    if (done == 0) { throw new IOException("Write returned zero bytes at byte " + (imageOffset + offset) + "."); }
                    offset += (int)done;
                }
            } finally {
                pin.Free();
            }
        }
    }
}
'@
    Add-Type -TypeDefinition $code -Language CSharp -ErrorAction Stop
}

function Write-AetherDeployRawDeviceImage {
    param(
        [Parameter(Mandatory = $true)][string]$DevicePath,
        [Parameter(Mandatory = $true)][string]$IsoPath,
        [scriptblock]$OnProgress = $null
    )
    Initialize-AetherDeployRawDiskWriter
    $callback = $null
    if ($OnProgress) { $callback = [Action[long,long]]$OnProgress }
    return [AetherDeploy.RawDiskWriter]::WriteImage($DevicePath, $IsoPath, $callback)
}

function Write-AetherDeployRawIso {
    param(
        [Parameter(Mandatory = $true)][string]$IsoPath,
        [Parameter(Mandatory = $true)][int]$DiskNumber,
        [scriptblock]$OnProgress = $null
    )
    $iso = Get-Item -LiteralPath $IsoPath -ErrorAction Stop
    $disks = @(Get-AetherDeployDisks)
    $target = $disks | Where-Object { $_.Number -eq $DiskNumber } | Select-Object -First 1
    if ($null -eq $target) { throw "Disk $DiskNumber was not found." }
    if ($target.IsSystem -or $target.HasWindows) {
        throw "Refusing to write to disk $DiskNumber because it holds Windows or the running system."
    }
    if ($target.SizeGB -lt 16) {
        throw "Disk $DiskNumber is smaller than the 16 GB minimum."
    }
    $scriptPath = Join-Path $env:TEMP ("aetherdeploy-diskpart-{0}.txt" -f [guid]::NewGuid().ToString("N"))
    try {
        @("select disk $DiskNumber", "clean", "exit") | Set-Content -LiteralPath $scriptPath -Encoding ASCII
        $diskpartOutput = & diskpart.exe /s $scriptPath 2>&1 | Out-String
        if ($LASTEXITCODE -ne 0) {
            throw ("diskpart could not clean disk {0}: {1}" -f $DiskNumber, $diskpartOutput)
        }
    } finally {
        Remove-Item -LiteralPath $scriptPath -Force -ErrorAction SilentlyContinue
    }
    Start-Sleep -Seconds 2

    $devicePath = "\\.\PhysicalDrive$DiskNumber"
    $written = Write-AetherDeployRawDeviceImage -DevicePath $devicePath -IsoPath $iso.FullName -OnProgress $OnProgress
    return [pscustomobject]@{ DiskNumber = $DiskNumber; BytesWritten = $written; IsoPath = $iso.FullName }
}

function Get-AetherDeployStatePath {
    $dir = Join-Path $env:ProgramData "AetherDeploy"
    if (-not (Test-Path -LiteralPath $dir)) {
        New-Item -ItemType Directory -Path $dir -Force | Out-Null
    }
    return (Join-Path $dir "state.json")
}

function Read-AetherDeployState {
    $path = Join-Path $env:ProgramData "AetherDeploy\state.json"
    if (-not (Test-Path -LiteralPath $path)) { return $null }
    try {
        return (Get-Content -LiteralPath $path -Raw | ConvertFrom-Json)
    } catch { return $null }
}

function Find-AetherDeployFreeDriveLetter {
    $used = @()
    try { $used = @(Get-PSDrive -PSProvider FileSystem | ForEach-Object { $_.Name.ToUpperInvariant() }) } catch { $used = @() }
    foreach ($code in ([char[]](90..68))) {
        $letter = [string]$code
        if ($used -notcontains $letter) { return $letter }
    }
    throw "No free drive letter is available to mount the EFI System Partition."
}

function Install-AetherDeployUefiEnvironment {
    param(
        [Parameter(Mandatory = $true)][string]$IsoPath,
        [Parameter(Mandatory = $true)]$Iso,
        [Parameter(Mandatory = $true)]$Hardware,
        [string]$LogPath = "",
        [scriptblock]$OnLog = $null
    )
    function Write-Log([string]$text) {
        if ($OnLog) { & $OnLog $text }
        if ($LogPath) { Add-Content -LiteralPath $LogPath -Value $text -ErrorAction SilentlyContinue }
    }
    if (-not $Hardware.IsUefi) { throw "Main-disk preparation is supported on UEFI systems only." }
    if (-not $Hardware.SystemDiskIsGpt) { throw "The Windows system disk is not GPT. Main-disk preparation needs an EFI System Partition." }
    if (-not $Iso.IsAetherOS) { throw "The selected image is not a valid AetherOS live image." }
    if (-not $Iso.HasUefiX64) { throw "The image does not contain EFI\BOOT\BOOTX64.EFI." }

    $fullIso = (Resolve-Path -LiteralPath $IsoPath).Path
    $isoSize = (Get-Item -LiteralPath $fullIso).Length
    $targetDir = Join-Path $env:SystemDrive "AetherOS"
    $targetIso = Join-Path $targetDir "aetheros.iso"
    $isoRelative = "AetherOS/aetheros.iso"

    $mounted = $null
    $mountedLetter = $null
    $efiLetter = $null
    try {
        Write-Log "Mounting the AetherOS image..."
        $mounted = Mount-DiskImage -ImagePath $fullIso -Access ReadOnly -PassThru -ErrorAction Stop
        Start-Sleep -Seconds 2
        $isoVolume = $mounted | Get-Volume -ErrorAction Stop
        if (-not $isoVolume -or -not $isoVolume.DriveLetter) { throw "Windows did not assign a drive letter to the mounted ISO." }
        $mountedLetter = ([string]$isoVolume.DriveLetter) + ":\"

        Write-Log ("Copying the image to {0}..." -f $targetIso)
        if (-not (Test-Path -LiteralPath $targetDir)) { New-Item -ItemType Directory -Path $targetDir -Force | Out-Null }
        $sourceIso = Join-Path $mountedLetter "live\filesystem.squashfs"
        if (-not (Test-Path -LiteralPath $sourceIso)) { throw "The mounted image does not contain live\filesystem.squashfs." }
        Copy-Item -LiteralPath $fullIso -Destination $targetIso -Force
        if ((Get-Item -LiteralPath $targetIso).Length -ne $isoSize) { throw "The ISO copy is incomplete." }

        Write-Log "Mounting the EFI System Partition..."
        $efiLetter = Find-AetherDeployFreeDriveLetter
        $mountVol = & "$env:SystemRoot\System32\mountvol.exe" ($efiLetter + ":") /S 2>&1 | Out-String
        if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath ($efiLetter + ":\"))) {
            $efiLetter = $null
            throw ("Could not mount the EFI System Partition: {0}" -f $mountVol)
        }
        $esp = $efiLetter + ":\"
        $espFreeMB = 0.0
        try {
            $info = New-Object System.IO.DriveInfo($efiLetter)
            $espFreeMB = [math]::Round([double]$info.AvailableFreeSpace / 1MB, 1)
        } catch { $espFreeMB = 9999.0 }
        if ($espFreeMB -lt 40) {
            throw ("The EFI System Partition has only {0} MB free. About 40 MB is needed for the GRUB files." -f $espFreeMB)
        }

        $efiDir = Join-Path $esp "EFI\AetherOS"
        $grubDir = Join-Path $esp "boot\grub"
        New-Item -ItemType Directory -Path $efiDir -Force | Out-Null
        New-Item -ItemType Directory -Path (Join-Path $grubDir "x86_64-efi") -Force | Out-Null
        $diskDir = Join-Path $esp ".disk"
        New-Item -ItemType Directory -Path $diskDir -Force | Out-Null

        $isoBoot = Join-Path $mountedLetter "EFI\BOOT"
        $bootLoader = Join-Path $isoBoot "BOOTX64.EFI"
        if (-not (Test-Path -LiteralPath $bootLoader)) { throw "The image does not contain EFI\BOOT\BOOTX64.EFI." }
        Copy-Item -LiteralPath $bootLoader -Destination (Join-Path $efiDir "BOOTX64.EFI") -Force
        $grubLoader = Join-Path $isoBoot "grubx64.efi"
        if (Test-Path -LiteralPath $grubLoader) {
            Copy-Item -LiteralPath $grubLoader -Destination (Join-Path $efiDir "grubx64.efi") -Force
        }

        Write-Log "Copying GRUB modules from the image..."
        $isoModules = Join-Path $mountedLetter "boot\grub\x86_64-efi"
        if (-not (Test-Path -LiteralPath $isoModules)) { throw "The image does not contain boot\grub\x86_64-efi." }
        Copy-Item -Path (Join-Path $isoModules "*") -Destination (Join-Path $grubDir "x86_64-efi") -Recurse -Force
        $isoFonts = Join-Path $mountedLetter "boot\grub\fonts"
        if (Test-Path -LiteralPath $isoFonts) {
            New-Item -ItemType Directory -Path (Join-Path $grubDir "fonts") -Force | Out-Null
            Copy-Item -Path (Join-Path $isoFonts "*") -Destination (Join-Path $grubDir "fonts") -Recurse -Force
        }
        $diskInfoSource = Join-Path $mountedLetter ".disk\info"
        if (Test-Path -LiteralPath $diskInfoSource) {
            Copy-Item -LiteralPath $diskInfoSource -Destination (Join-Path $diskDir "info") -Force
        } else {
            Set-Content -LiteralPath (Join-Path $diskDir "info") -Value "AetherOS 2.2.0 live installer" -Encoding ASCII
        }

        $grubCfg = New-AetherDeployGrubCfg -IsoRelativePath $isoRelative -KernelPath ("/live/" + $Iso.KernelFile) -InitrdPath ("/live/" + $Iso.InitrdFile)
        Set-Content -LiteralPath (Join-Path $grubDir "grub.cfg") -Value $grubCfg -Encoding ASCII

        Write-Log "Adding the Windows Boot Manager entry..."
        $bcdOutput = & "$env:SystemRoot\System32\bcdedit.exe" /copy "{bootmgr}" /d "AetherOS Installer" 2>&1 | Out-String
        if ($bcdOutput -notmatch "(\{[a-fA-F0-9-]+\})") {
            throw ("Could not create the boot entry: {0}" -f $bcdOutput)
        }
        $guid = $Matches[1]
        & "$env:SystemRoot\System32\bcdedit.exe" /set $guid path "\EFI\AetherOS\BOOTX64.EFI" | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "Could not set the boot entry path." }
        # Keep the entry last in the firmware boot order. bootsequence starts it
        # once on the next boot only; after that Windows Boot Manager is first
        # again. Putting it first made every later restart return to the live
        # installer ISO, so AetherOS Welcome kept offering "Install System".
        & "$env:SystemRoot\System32\bcdedit.exe" /set "{fwbootmgr}" displayorder $guid /addlast | Out-Null
        & "$env:SystemRoot\System32\bcdedit.exe" /set "{fwbootmgr}" bootsequence $guid | Out-Null

        $state = [ordered]@{
            Guid        = $guid
            IsoPath     = $targetIso
            IsoRelative = $isoRelative
            EfiDir      = "EFI\AetherOS"
            GrubDir     = "boot\grub"
            DiskInfo    = ".disk\info"
            CreatedUtc  = [DateTime]::UtcNow.ToString("yyyy-MM-ddTHH:mm:ssZ")
        }
        $statePath = Get-AetherDeployStatePath
        ($state | ConvertTo-Json) | Set-Content -LiteralPath $statePath -Encoding UTF8
        Write-Log ("Boot entry {0} created. Next start will boot the AetherOS installer." -f $guid)
        return [pscustomobject]$state
    }
    finally {
        if ($efiLetter) {
            & "$env:SystemRoot\System32\mountvol.exe" ($efiLetter + ":") /D 2>&1 | Out-Null
        }
        if ($mounted) {
            Dismount-DiskImage -ImagePath $fullIso -ErrorAction SilentlyContinue | Out-Null
        }
    }
}

function Remove-AetherDeployEnvironment {
    param([scriptblock]$OnLog = $null)
    function Write-Log([string]$text) { if ($OnLog) { & $OnLog $text } }
    $state = Read-AetherDeployState
    if ($null -eq $state) { return $false }
    Write-Log "Removing the prepared AetherOS boot environment..."
    if ($state.PSObject.Properties.Name -contains "Guid" -and $state.Guid) {
        & "$env:SystemRoot\System32\bcdedit.exe" /delete $state.Guid /f 2>&1 | Out-Null
    }
    $efiLetter = $null
    try {
        $efiLetter = Find-AetherDeployFreeDriveLetter
        & "$env:SystemRoot\System32\mountvol.exe" ($efiLetter + ":") /S 2>&1 | Out-Null
        if ($LASTEXITCODE -eq 0 -and (Test-Path -LiteralPath ($efiLetter + ":\"))) {
            $esp = $efiLetter + ":\"
            foreach ($relative in @("EFI\AetherOS", "boot\grub\x86_64-efi", "boot\grub\fonts")) {
                $path = Join-Path $esp $relative
                if (Test-Path -LiteralPath $path) { Remove-Item -LiteralPath $path -Recurse -Force -ErrorAction SilentlyContinue }
            }
            foreach ($relative in @("boot\grub\grub.cfg", ".disk\info")) {
                $path = Join-Path $esp $relative
                if (Test-Path -LiteralPath $path) { Remove-Item -LiteralPath $path -Force -ErrorAction SilentlyContinue }
            }
            foreach ($dir in @("boot\grub", "boot", ".disk")) {
                $path = Join-Path $esp $dir
                if ((Test-Path -LiteralPath $path) -and -not (Get-ChildItem -LiteralPath $path -Force -ErrorAction SilentlyContinue)) {
                    Remove-Item -LiteralPath $path -Force -ErrorAction SilentlyContinue
                }
            }
        }
    } finally {
        if ($efiLetter) { & "$env:SystemRoot\System32\mountvol.exe" ($efiLetter + ":") /D 2>&1 | Out-Null }
    }
    $statePath = Join-Path $env:ProgramData "AetherDeploy\state.json"
    if (Test-Path -LiteralPath $statePath) { Remove-Item -LiteralPath $statePath -Force -ErrorAction SilentlyContinue }
    Write-Log "The prepared boot entry and GRUB files were removed. Windows was not changed."
    return $true
}

# ---------------------------------------------------------------------------
# GitHub release downloads.
# ---------------------------------------------------------------------------

$script:AetherDeployReleaseApiUrl = "https://api.github.com/repos/LineXin/AetherOS-linux/releases/latest"
$script:AetherDeployReleasePageUrl = "https://github.com/LineXin/AetherOS-linux/releases/latest"

function Get-AetherDeployDesktopChoices {
    return @(
        [pscustomobject]@{ Label = "XFCE (light, recommended)"; Edition = "XFCE" },
        [pscustomobject]@{ Label = "MATE"; Edition = "MATE" },
        [pscustomobject]@{ Label = "GNOME"; Edition = "GNOME" },
        [pscustomobject]@{ Label = "Cinnamon"; Edition = "CINNAMON" },
        [pscustomobject]@{ Label = "LXQt"; Edition = "LXQT" },
        [pscustomobject]@{ Label = "i3"; Edition = "I3" },
        [pscustomobject]@{ Label = "IceWM"; Edition = "ICEWM" },
        [pscustomobject]@{ Label = "Openbox"; Edition = "OPENBOX" },
        [pscustomobject]@{ Label = "Fluxbox"; Edition = "FLUXBOX" },
        [pscustomobject]@{ Label = "Graphical Installer (small)"; Edition = "INSTALLER" }
    )
}

function Get-AetherDeployReleaseDownloadPlan {
    param(
        [Parameter(Mandatory = $true)]$Release,
        [Parameter(Mandatory = $true)][string]$Edition,
        [string]$Arch = "amd64"
    )
    $editionCode = $Edition.Trim().ToUpperInvariant()
    if ($editionCode -notmatch '^[A-Z0-9]+$') { throw "Invalid desktop edition: $Edition" }
    $archCode = $Arch.Trim().ToLowerInvariant()
    if ($archCode -notmatch '^[a-z0-9]+$') { throw "Invalid architecture: $Arch" }
    $tag = [string]$Release.tag_name
    if (-not $tag) { throw "The GitHub release has no tag name." }
    $version = $tag.Trim()
    if ($version.StartsWith("v") -or $version.StartsWith("V")) { $version = $version.Substring(1) }
    if ($version -notmatch '^\d+(\.\d+)+$') { throw "Unexpected release tag: $tag" }
    $isoName = "AetherOS-{0}-{1}-{2}.iso" -f $version, $archCode, $editionCode
    $whole = $null
    $parts = @()
    $checksumsUrl = ""
    $pattern = '^' + [regex]::Escape($isoName) + '\.part-(\d+)$'
    foreach ($asset in @($Release.assets)) {
        $name = [string]$asset.name
        if (-not $name) { continue }
        if ($name -ieq "SHA256SUMS") {
            $checksumsUrl = [string]$asset.browser_download_url
            continue
        }
        if ($name -ieq $isoName) {
            $whole = [pscustomobject]@{ Name = $name; Url = [string]$asset.browser_download_url; Size = [long]$asset.size; PartIndex = 0 }
            continue
        }
        if ($name -match $pattern) {
            $partNumber = [int]$Matches[1]
            $parts += [pscustomobject]@{ Name = $name; Url = [string]$asset.browser_download_url; Size = [long]$asset.size; PartIndex = $partNumber }
        }
    }
    if ($whole) {
        $list = @($whole)
        $isSplit = $false
    } elseif ($parts.Count -gt 0) {
        $list = @($parts | Sort-Object PartIndex)
        $isSplit = $true
    } else {
        throw ("The latest AetherOS release ({0}) does not contain the {1} image for {2}. Check the release page: {3}" -f $tag, $editionCode, $archCode, $script:AetherDeployReleasePageUrl)
    }
    $size = [long]0
    foreach ($item in $list) { $size += [long]$item.Size }
    return [pscustomobject]@{
        Tag          = $tag
        Version      = $version
        Edition      = $editionCode
        Arch         = $archCode
        IsoName      = $isoName
        IsSplit      = $isSplit
        Parts        = $list
        SizeBytes    = $size
        ChecksumsUrl = $checksumsUrl
    }
}

function Get-AetherDeployChecksumForFile {
    param(
        [AllowEmptyString()][string]$ChecksumText,
        [Parameter(Mandatory = $true)][string]$FileName
    )
    if (-not $ChecksumText) { return "" }
    foreach ($line in ($ChecksumText -split "`r?`n")) {
        $entry = $line.Trim()
        if (-not $entry) { continue }
        if ($entry -match '^([0-9a-fA-F]{64})\s+\*?(.+)$') {
            $hash = $Matches[1].ToLowerInvariant()
            $name = $Matches[2].Trim()
            if ($name -ieq $FileName) { return $hash }
        }
    }
    return ""
}

function Get-AetherDeployLatestRelease {
    param([string]$ApiUrl = $script:AetherDeployReleaseApiUrl)
    try { [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12 } catch { }
    $headers = @{ "User-Agent" = "AetherDeploy"; "Accept" = "application/vnd.github+json" }
    return (Invoke-RestMethod -Uri $ApiUrl -Headers $headers -TimeoutSec 60 -ErrorAction Stop)
}

function Save-AetherDeployUrlToFile {
    param(
        [Parameter(Mandatory = $true)][string]$Url,
        [Parameter(Mandatory = $true)][string]$Path,
        [scriptblock]$OnWritten = $null
    )
    try { [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12 } catch { }
    $request = [System.Net.WebRequest]::Create($Url)
    $request.UserAgent = "AetherDeploy"
    $request.AllowAutoRedirect = $true
    $request.Timeout = 60000
    $request.ReadWriteTimeout = 300000
    $response = $request.GetResponse()
    try {
        $stream = $response.GetResponseStream()
        $file = [System.IO.File]::Create($Path)
        try {
            $buffer = New-Object byte[] (1024 * 1024)
            [long]$written = 0
            while (($read = $stream.Read($buffer, 0, $buffer.Length)) -gt 0) {
                $file.Write($buffer, 0, $read)
                $written += $read
                if ($OnWritten) { & $OnWritten $written }
            }
        } finally {
            $file.Dispose()
            $stream.Dispose()
        }
    } finally {
        $response.Close()
    }
}

function Save-AetherDeployIsoDownload {
    param(
        [Parameter(Mandatory = $true)][string]$Edition,
        [string]$DestinationDirectory = "",
        [string]$Arch = "amd64",
        [string]$ApiUrl = "",
        [scriptblock]$OnLog = $null,
        [scriptblock]$OnProgress = $null
    )
    function Write-DlLog([string]$text) {
        if ($OnLog) { & $OnLog $text }
    }
    if (-not $ApiUrl) { $ApiUrl = $script:AetherDeployReleaseApiUrl }
    if (-not $DestinationDirectory) {
        $userProfile = $env:USERPROFILE
        if (-not $userProfile) { $userProfile = [Environment]::GetFolderPath("UserProfile") }
        $DestinationDirectory = Join-Path $userProfile "Downloads\AetherOS"
    }
    if (-not (Test-Path -LiteralPath $DestinationDirectory)) {
        New-Item -ItemType Directory -Path $DestinationDirectory -Force | Out-Null
    }
    Get-ChildItem -LiteralPath $DestinationDirectory -Directory -Filter ".download-*" -ErrorAction SilentlyContinue |
        Remove-Item -Recurse -Force -ErrorAction SilentlyContinue

    Write-DlLog "Reading the latest AetherOS release from GitHub..."
    $release = Get-AetherDeployLatestRelease -ApiUrl $ApiUrl
    $plan = Get-AetherDeployReleaseDownloadPlan -Release $release -Edition $Edition -Arch $Arch
    $finalPath = Join-Path $DestinationDirectory $plan.IsoName
    $downloadDir = Join-Path $DestinationDirectory (".download-" + [guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Path $downloadDir -Force | Out-Null
    $tempFinal = Join-Path $downloadDir $plan.IsoName
    try {
        $totalBytes = [long]$plan.SizeBytes
        Write-DlLog ("Downloading {0} (AetherOS {1}, {2} edition, {3} MB)..." -f $plan.IsoName, $plan.Version, $plan.Edition, [math]::Round($totalBytes / 1MB, 1))
        if ($plan.IsSplit) {
            $partPaths = @()
            [long]$doneBytes = 0
            $index = 0
            foreach ($part in @($plan.Parts)) {
                $index++
                $partPath = Join-Path $downloadDir ([System.IO.Path]::GetFileName([string]$part.Name))
                Write-DlLog ("Downloading part {0} of {1}: {2}" -f $index, @($plan.Parts).Count, $part.Name)
                $baseBytes = $doneBytes
                $partSize = [long]$part.Size
                $progress = {
                    param($written)
                    if ($OnProgress) { & $OnProgress ($baseBytes + [long]$written) $totalBytes }
                }
                Save-AetherDeployUrlToFile -Url ([string]$part.Url) -Path $partPath -OnWritten $progress
                $actualPart = (Get-Item -LiteralPath $partPath).Length
                if ($partSize -gt 0 -and $actualPart -ne $partSize) {
                    throw ("The download of {0} is incomplete: {1} of {2} bytes." -f $part.Name, $actualPart, $partSize)
                }
                $doneBytes += $actualPart
                $partPaths += $partPath
            }
            Write-DlLog "Combining the downloaded parts..."
            $outStream = [System.IO.File]::Create($tempFinal)
            try {
                foreach ($partPath in $partPaths) {
                    $inStream = [System.IO.File]::OpenRead($partPath)
                    try { $inStream.CopyTo($outStream, 4 * 1024 * 1024) } finally { $inStream.Dispose() }
                }
            } finally {
                $outStream.Dispose()
            }
            foreach ($partPath in $partPaths) { Remove-Item -LiteralPath $partPath -Force -ErrorAction SilentlyContinue }
        } else {
            $single = @($plan.Parts)[0]
            $progress = {
                param($written)
                if ($OnProgress) { & $OnProgress ([long]$written) $totalBytes }
            }
            Save-AetherDeployUrlToFile -Url ([string]$single.Url) -Path $tempFinal -OnWritten $progress
            $actual = (Get-Item -LiteralPath $tempFinal).Length
            if ([long]$single.Size -gt 0 -and $actual -ne [long]$single.Size) {
                throw ("The downloaded file is incomplete: {0} of {1} bytes." -f $actual, $single.Size)
            }
        }

        if ($totalBytes -gt 0) {
            $actualIso = (Get-Item -LiteralPath $tempFinal).Length
            if ($actualIso -ne $totalBytes) {
                throw ("The downloaded image has an unexpected size: {0} of {1} bytes." -f $actualIso, $totalBytes)
            }
        }

        $expected = ""
        if ($plan.ChecksumsUrl) {
            $checksumsPath = Join-Path $downloadDir "SHA256SUMS"
            Write-DlLog "Downloading SHA256SUMS..."
            try {
                Save-AetherDeployUrlToFile -Url ([string]$plan.ChecksumsUrl) -Path $checksumsPath
                $checksumText = Get-Content -LiteralPath $checksumsPath -Raw -ErrorAction Stop
                $expected = Get-AetherDeployChecksumForFile -ChecksumText $checksumText -FileName ([string]$plan.IsoName)
            } catch {
                Write-DlLog ("Could not download SHA256SUMS: {0}" -f $_.Exception.Message)
            }
        }
        if ($expected) {
            Write-DlLog "Checking the SHA256 checksum..."
            $actualHash = (Get-FileHash -LiteralPath $tempFinal -Algorithm SHA256).Hash.ToLowerInvariant()
            if ($actualHash -ne $expected) {
                throw ("SHA256 checksum mismatch: expected {0}, got {1}." -f $expected, $actualHash)
            }
            Write-DlLog "SHA256 checksum verified."
        } else {
            Write-DlLog "SHA256SUMS does not list this image; the checksum was not verified."
        }

        if (Test-Path -LiteralPath $finalPath) {
            Remove-Item -LiteralPath $finalPath -Force
        }
        Move-Item -LiteralPath $tempFinal -Destination $finalPath
        $finalSize = (Get-Item -LiteralPath $finalPath).Length
        if ($OnProgress -and $totalBytes -gt 0) { & $OnProgress $totalBytes $totalBytes }
        Write-DlLog ("Saved {0} ({1} MB)" -f $finalPath, [math]::Round($finalSize / 1MB, 1))
        return [pscustomobject]@{
            IsoPath   = $finalPath
            IsoName   = $plan.IsoName
            Version   = $plan.Version
            Edition   = $plan.Edition
            SizeBytes = $finalSize
        }
    } finally {
        Remove-Item -LiteralPath $downloadDir -Recurse -Force -ErrorAction SilentlyContinue
    }
}
