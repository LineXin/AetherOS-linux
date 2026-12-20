#requires -Version 5.1
# Tests for the AetherDeploy core logic. No real disk is touched.
$ErrorActionPreference = "Stop"
$scriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$rootDir = Split-Path -Parent $scriptDir
. (Join-Path (Join-Path $rootDir "lib") "AetherDeploy.Core.ps1")

$failures = 0
function Assert-True {
    param([bool]$Condition, [string]$Message)
    if ($Condition) { Write-Host ("PASS: {0}" -f $Message) }
    else { Write-Host ("FAIL: {0}" -f $Message); $script:failures++ }
}

# --- Confirmation text ---
Assert-True (Test-ConfirmationText -DiskNumber 3 -Text "ERASE DISK 3") "Accepts the exact confirmation text"
Assert-True (-not (Test-ConfirmationText -DiskNumber 3 -Text "erase disk 3")) "Rejects lowercase confirmation text"
Assert-True (-not (Test-ConfirmationText -DiskNumber 3 -Text "ERASE DISK 4")) "Rejects a confirmation for another disk"
Assert-True (-not (Test-ConfirmationText -DiskNumber 3 -Text " ERASE DISK 3 extra")) "Rejects trailing text"
Assert-True (-not (Test-ConfirmationText -DiskNumber 3 -Text "")) "Rejects an empty confirmation"

# --- ISO inspection against a synthetic folder tree ---
$tempBase = [System.IO.Path]::GetTempPath()
$temp = Join-Path $tempBase ("aetherdeploy-test-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path (Join-Path $temp "live") -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $temp "EFI\BOOT") -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $temp "isolinux") -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $temp ".disk") -Force | Out-Null
Set-Content -LiteralPath (Join-Path $temp "live\vmlinuz-6.12.0-amd64") -Value "kernel"
Set-Content -LiteralPath (Join-Path $temp "live\initrd.img-6.12.0-amd64") -Value "initrd"
Set-Content -LiteralPath (Join-Path $temp "live\filesystem.squashfs") -Value "squashfs"
Set-Content -LiteralPath (Join-Path $temp "EFI\BOOT\BOOTX64.EFI") -Value "efi"
Set-Content -LiteralPath (Join-Path $temp "isolinux\isolinux.cfg") -Value "cfg"
Set-Content -LiteralPath (Join-Path $temp ".disk\info") -Value "AetherOS 2.2.0 amd64"

$validIso = Get-AetherDeployIsoInfoFromRoot -Root $temp -VolumeLabel "AETHEROS-INSTALLER"
Assert-True $validIso.IsAetherOS "Recognises an AetherOS live image"
Assert-True ($validIso.KernelFile -eq "vmlinuz-6.12.0-amd64") "Finds the versioned kernel file name"
Assert-True ($validIso.InitrdFile -eq "initrd.img-6.12.0-amd64") "Finds the versioned initrd file name"
Assert-True ($validIso.HasUefiX64 -and $validIso.HasBios) "Detects both UEFI and BIOS boot files"

$otherIso = Get-AetherDeployIsoInfoFromRoot -Root $temp -VolumeLabel "DEBIAN-LIVE"
Assert-True $otherIso.IsAetherOS "Accepts the .disk/info AetherOS marker even with another volume label"

$badTemp = Join-Path $tempBase ("aetherdeploy-bad-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path (Join-Path $badTemp "live") -Force | Out-Null
Set-Content -LiteralPath (Join-Path $badTemp "live\vmlinuz") -Value "kernel"
$badIso = Get-AetherDeployIsoInfoFromRoot -Root $badTemp -VolumeLabel "SOMETHING"
Assert-True (-not $badIso.IsAetherOS) "Rejects a folder that is not an AetherOS live image"

# --- GRUB configuration ---
$cfg = New-AetherDeployGrubCfg -IsoRelativePath "AetherOS/aetheros.iso" -KernelPath "/live/vmlinuz-6.12.0-amd64" -InitrdPath "/live/initrd.img-6.12.0-amd64"
Assert-True ($cfg -match 'loopback loop \$isofile') "GRUB config uses a loopback mount"
Assert-True ($cfg -match 'findiso=\$isofile') "GRUB config passes findiso to live-boot"
Assert-True ($cfg -match 'aetheros\.installer=1') "GRUB config starts the graphical installer"
Assert-True ($cfg -match "windows") "GRUB config keeps a Windows Boot Manager fallback entry"
Assert-True ($cfg -match '/live/vmlinuz-6\.12\.0-amd64') "GRUB config uses the real kernel path"

# --- Compatibility checks with synthetic hardware ---
function New-TestHardware {
    param([bool]$Uefi = $true, [bool]$Secure = $false, [bool]$Gpt = $true, [double]$Free = 20.0)
    return [pscustomobject]@{
        Firmware = $(if ($Uefi) { "UEFI" } else { "Legacy" })
        IsUefi = $Uefi
        SecureBoot = $Secure
        SecureBootKnown = $true
        RamGB = 8.0
        OSArch64 = $true
        IsAdministrator = $true
        SystemDiskNumber = 0
        SystemDiskSummary = "Disk 0"
        SystemDiskIsGpt = $Gpt
        SystemDriveFreeGB = $Free
        Disks = @(
            [pscustomobject]@{ Number = 0; FriendlyName = "System SSD"; SizeGB = 500; BusType = "NVMe"; PartitionStyle = "GPT"; IsSystem = $true; HasWindows = $true; Volumes = @("C:") },
            [pscustomobject]@{ Number = 1; FriendlyName = "Data HDD"; SizeGB = 200; BusType = "SATA"; PartitionStyle = "MBR"; IsSystem = $false; HasWindows = $false; Volumes = @() },
            [pscustomobject]@{ Number = 2; FriendlyName = "Tiny USB"; SizeGB = 8; BusType = "USB"; PartitionStyle = "MBR"; IsSystem = $false; HasWindows = $false; Volumes = @() }
        )
    }
}
function New-TestIso {
    param([bool]$Valid = $true)
    return [pscustomobject]@{
        IsAetherOS = $Valid
        VolumeLabel = "AETHEROS"
        KernelFile = "vmlinuz"
        InitrdFile = "initrd.img"
        HasKernel = $true
        HasInitrd = $true
        HasSquashfs = $true
        HasBios = $true
        HasUefiX64 = $true
        HasUefiArm64 = $false
        IsoPath = "C:\test.iso"
        SizeBytes = [long](2.0 * 1GB)
        Errors = @()
    }
}

$hw = New-TestHardware
$iso = New-TestIso
$checks = Test-AetherDeployCompatibility -Hardware $hw -Iso $iso -Mode "AdditionalDisk" -TargetDisk 1
Assert-True (Test-AetherDeployChecksPassed -Checks $checks) "Additional disk on a separate data disk passes"

$checks = Test-AetherDeployCompatibility -Hardware $hw -Iso $iso -Mode "AdditionalDisk" -TargetDisk 0
Assert-True (-not (Test-AetherDeployChecksPassed -Checks $checks)) "Refuses the Windows system disk as an additional disk"

$checks = Test-AetherDeployCompatibility -Hardware $hw -Iso $iso -Mode "AdditionalDisk" -TargetDisk 2
Assert-True (-not (Test-AetherDeployChecksPassed -Checks $checks)) "Refuses a disk smaller than 16 GB"

$checks = Test-AetherDeployCompatibility -Hardware $hw -Iso $iso -Mode "MainDisk" -TargetDisk -1
Assert-True (Test-AetherDeployChecksPassed -Checks $checks) "Main-disk preparation passes on UEFI + GPT with enough free space"

$hwLegacy = New-TestHardware -Uefi $false
$checks = Test-AetherDeployCompatibility -Hardware $hwLegacy -Iso $iso -Mode "MainDisk" -TargetDisk -1
Assert-True (-not (Test-AetherDeployChecksPassed -Checks $checks)) "Main-disk preparation is refused on Legacy BIOS"

$hwTight = New-TestHardware -Free 1.0
$checks = Test-AetherDeployCompatibility -Hardware $hwTight -Iso $iso -Mode "MainDisk" -TargetDisk -1
Assert-True (-not (Test-AetherDeployChecksPassed -Checks $checks)) "Main-disk preparation is refused without free space for the ISO copy"

$checks = Test-AetherDeployCompatibility -Hardware $hw -Iso (New-TestIso -Valid $false) -Mode "AdditionalDisk" -TargetDisk 1
Assert-True (-not (Test-AetherDeployChecksPassed -Checks $checks)) "Refuses an image that is not AetherOS"

Remove-Item -LiteralPath $temp -Recurse -Force -ErrorAction SilentlyContinue
Remove-Item -LiteralPath $badTemp -Recurse -Force -ErrorAction SilentlyContinue

if ($failures -gt 0) {
    Write-Host ("{0} test(s) failed." -f $failures)
    exit 1
}
Write-Host "All AetherDeploy core tests passed."
exit 0
