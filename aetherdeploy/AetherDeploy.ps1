#requires -Version 5.1
<#
    AetherDeploy - install AetherOS from Windows without a USB stick.
    GUI: WPF. Core logic: lib\AetherDeploy.Core.ps1.
    Worker mode (-WorkerAction) runs destructive or long operations in a child
    process so the window stays responsive and progress can be shown.
    All text in this file is ASCII so Windows PowerShell 5.1 reads it correctly.
#>
param(
    [string]$WorkerAction = "",
    [string]$IsoPath = "",
    [int]$DiskNumber = -1,
    [string]$LogPath = "",
    [string]$ProgressPath = ""
)

$ErrorActionPreference = "Stop"
$scriptDir = ""
try { $scriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path } catch { $scriptDir = "" }
# When AetherDeploy runs as the compiled AetherDeploy.exe, the core library is
# already inlined by build-exe.ps1 and the script relaunches itself.
$script:launcherPath = $PSCommandPath
$script:launcherIsExe = $false
try {
    $modulePath = [System.Diagnostics.Process]::GetCurrentProcess().MainModule.FileName
    if ($modulePath -and ([System.IO.Path]::GetFileNameWithoutExtension($modulePath) -ieq "AetherDeploy")) {
        $script:launcherPath = $modulePath
        $script:launcherIsExe = $true
    }
} catch { }
if (-not $script:launcherPath) { $script:launcherPath = $MyInvocation.MyCommand.Path }
if ($scriptDir) {
    $corePath = Join-Path $scriptDir "lib\AetherDeploy.Core.ps1"
    if (Test-Path -LiteralPath $corePath) { . $corePath }
}

function Write-WorkerLog {
    param([string]$Path, [string]$Text)
    if ($Path) {
        Add-Content -LiteralPath $Path -Value ("[{0}] {1}" -f (Get-Date -Format "HH:mm:ss"), $Text) -Encoding UTF8 -ErrorAction SilentlyContinue
    }
}

# ---------------------------------------------------------------------------
# Worker mode: runs in a child process started by the GUI.
# ---------------------------------------------------------------------------
if ($WorkerAction) {
    try {
        if ($WorkerAction -eq "DeployDisk") {
            if (-not $IsoPath -or $DiskNumber -lt 0) { throw "DeployDisk needs IsoPath and DiskNumber." }
            Write-WorkerLog -Path $LogPath -Text ("Writing {0} to disk {1}..." -f $IsoPath, $DiskNumber)
            $progress = {
                param($written, $total)
                if ($ProgressPath -and $total -gt 0) {
                    $percent = [int][math]::Floor(($written * 100.0) / $total)
                    Set-Content -LiteralPath $ProgressPath -Value ("PROGRESS:{0}" -f $percent) -Encoding ASCII -ErrorAction SilentlyContinue
                }
            }
            $result = Write-AetherDeployRawIso -IsoPath $IsoPath -DiskNumber $DiskNumber -OnProgress $progress
            Write-WorkerLog -Path $LogPath -Text ("Wrote {0} bytes to disk {1}." -f $result.BytesWritten, $result.DiskNumber)
            if ($ProgressPath) { Set-Content -LiteralPath $ProgressPath -Value "PROGRESS:100" -Encoding ASCII -ErrorAction SilentlyContinue }
            exit 0
        }
        elseif ($WorkerAction -eq "PrepareUefi") {
            if (-not $IsoPath) { throw "PrepareUefi needs IsoPath." }
            Write-WorkerLog -Path $LogPath -Text "Checking the AetherOS image..."
            $iso = Get-AetherDeployIsoInfo -IsoPath $IsoPath
            $hardware = Get-AetherDeployHardware
            if ($LogPath) { Remove-Item -LiteralPath $LogPath -Force -ErrorAction SilentlyContinue }
            $onLog = {
                param($line)
                Write-WorkerLog -Path $LogPath -Text $line
            }
            $state = Install-AetherDeployUefiEnvironment -IsoPath $IsoPath -Iso $iso -Hardware $hardware -OnLog $onLog
            if ($ProgressPath) { Set-Content -LiteralPath $ProgressPath -Value "PROGRESS:100" -Encoding ASCII -ErrorAction SilentlyContinue }
            Write-WorkerLog -Path $LogPath -Text ("Prepared boot entry {0}." -f $state.Guid)
            exit 0
        }
        elseif ($WorkerAction -eq "RemoveUefi") {
            $onLog = { param($line) Write-WorkerLog -Path $LogPath -Text $line }
            $removed = Remove-AetherDeployEnvironment -OnLog $onLog
            if ($removed) { exit 0 } else { Write-WorkerLog -Path $LogPath -Text "No prepared environment was found."; exit 0 }
        }
        else {
            throw ("Unknown worker action: {0}" -f $WorkerAction)
        }
    } catch {
        Write-WorkerLog -Path $LogPath -Text ("ERROR: {0}" -f $_.Exception.Message)
        exit 1
    }
}

# ---------------------------------------------------------------------------
# GUI mode.
# ---------------------------------------------------------------------------
Add-Type -AssemblyName PresentationFramework
Add-Type -AssemblyName PresentationCore
Add-Type -AssemblyName WindowsBase
Add-Type -AssemblyName System.Windows.Forms

if (-not (Test-AetherDeployAdministrator)) {
    try {
        if ($script:launcherIsExe) {
            Start-Process -FilePath $script:launcherPath -Verb RunAs | Out-Null
        } else {
            Start-Process -FilePath "powershell.exe" -Verb RunAs -ArgumentList @("-NoProfile", "-ExecutionPolicy", "Bypass", "-File", $PSCommandPath) | Out-Null
        }
        exit 0
    } catch {
        [System.Windows.MessageBox]::Show("AetherDeploy needs Administrator privileges. Right-click AetherDeploy.exe or AetherDeploy.cmd and choose 'Run as administrator'.", "AetherDeploy") | Out-Null
        exit 1
    }
}

[xml]$xaml = @'
<Window xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
        xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
        Title="AetherDeploy - AetherOS Installer for Windows"
        Width="940" Height="740" MinWidth="880" MinHeight="680"
        WindowStartupLocation="CenterScreen" Background="#11161b" Foreground="#f3eee9"
        FontFamily="Segoe UI" FontSize="13">
  <Window.Resources>
    <Style TargetType="Button">
      <Setter Property="Background" Value="#222a31"/>
      <Setter Property="Foreground" Value="#f3eee9"/>
      <Setter Property="BorderBrush" Value="#36414b"/>
      <Setter Property="BorderThickness" Value="1"/>
      <Setter Property="Padding" Value="14,8"/>
      <Setter Property="Margin" Value="6,0,0,0"/>
      <Setter Property="Cursor" Value="Hand"/>
    </Style>
    <Style x:Key="AccentButton" TargetType="Button">
      <Setter Property="Background" Value="#e96f4b"/>
      <Setter Property="Foreground" Value="#ffffff"/>
      <Setter Property="BorderThickness" Value="0"/>
      <Setter Property="Padding" Value="16,8"/>
      <Setter Property="Margin" Value="6,0,0,0"/>
      <Setter Property="FontWeight" Value="Bold"/>
      <Setter Property="Cursor" Value="Hand"/>
    </Style>
    <Style TargetType="TextBox">
      <Setter Property="Background" Value="#161b26"/>
      <Setter Property="Foreground" Value="#f3eee9"/>
      <Setter Property="BorderBrush" Value="#36414b"/>
      <Setter Property="BorderThickness" Value="1"/>
      <Setter Property="Padding" Value="8,6"/>
    </Style>
    <Style TargetType="ComboBox">
      <Setter Property="Padding" Value="8,6"/>
      <Setter Property="Margin" Value="0,6,0,6"/>
    </Style>
    <Style TargetType="CheckBox">
      <Setter Property="Foreground" Value="#f3eee9"/>
      <Setter Property="Margin" Value="0,8,0,4"/>
    </Style>
    <Style TargetType="RadioButton">
      <Setter Property="Foreground" Value="#f3eee9"/>
      <Setter Property="Margin" Value="0,8,0,4"/>
    </Style>
    <Style TargetType="TextBlock">
      <Setter Property="TextWrapping" Value="Wrap"/>
    </Style>
  </Window.Resources>
  <Grid>
    <Grid.RowDefinitions>
      <RowDefinition Height="Auto"/>
      <RowDefinition Height="*"/>
      <RowDefinition Height="Auto"/>
    </Grid.RowDefinitions>

    <Border Grid.Row="0" Background="#171d23" BorderBrush="#252e36" BorderThickness="0,0,0,1" Padding="20,12">
      <StackPanel Orientation="Horizontal">
        <Border Background="#e96f4b" CornerRadius="12" Width="42" Height="42">
          <TextBlock Text="A" FontSize="22" FontWeight="Black" Foreground="#ffffff" HorizontalAlignment="Center" VerticalAlignment="Center"/>
        </Border>
        <StackPanel Margin="12,0,0,0" VerticalAlignment="Center">
          <TextBlock Text="AetherDeploy" FontSize="18" FontWeight="Bold" Foreground="#fff6f0"/>
          <TextBlock Text="AETHEROS INSTALLER FOR WINDOWS  -  PURE. FAST. REFINED." FontSize="10" Foreground="#89949e"/>
        </StackPanel>
      </StackPanel>
    </Border>

    <Grid Grid.Row="1" Margin="24,16,24,10">
      <StackPanel x:Name="PanelWelcome">
        <TextBlock Text="Install AetherOS without a USB stick" FontSize="24" FontWeight="Bold" Foreground="#fff6f0"/>
        <TextBlock Margin="0,10,0,0" Foreground="#c7d0df" Text="AetherDeploy prepares a bootable AetherOS installer on this Windows computer. Choose a method, review the checks and confirm before anything is written."/>
        <Border Background="#171d23" BorderBrush="#252e36" BorderThickness="1" CornerRadius="10" Padding="16" Margin="0,18,0,0">
          <StackPanel>
            <TextBlock Text="THIS COMPUTER" FontSize="10" FontWeight="Bold" Foreground="#89949e"/>
            <TextBlock x:Name="WelcomeSummary" Margin="0,8,0,0" Foreground="#e8ebf2"/>
          </StackPanel>
        </Border>
        <Border Background="#171d23" BorderBrush="#252e36" BorderThickness="1" CornerRadius="10" Padding="16" Margin="0,12,0,0">
          <StackPanel>
            <TextBlock Text="TWO METHODS" FontSize="10" FontWeight="Bold" Foreground="#89949e"/>
            <TextBlock Margin="0,8,0,0" Foreground="#e8ebf2" Text="1. Additional disk: writes the AetherOS image to a separate HDD or SSD. Windows on the other disk is not touched. Strong confirmation is required."/>
            <TextBlock Margin="0,6,0,0" Foreground="#e8ebf2" Text="2. Main disk (UEFI only, experimental): copies the ISO to C:\AetherOS, adds a temporary boot entry and starts the AetherOS installer on the next restart. Partitions are not changed by AetherDeploy."/>
          </StackPanel>
        </Border>
      </StackPanel>

      <StackPanel x:Name="PanelIso" Visibility="Collapsed">
        <TextBlock Text="Select the AetherOS image" FontSize="24" FontWeight="Bold" Foreground="#fff6f0"/>
        <TextBlock Margin="0,10,0,0" Foreground="#c7d0df" Text="Choose an AetherOS ISO file. AetherDeploy checks that it is an AetherOS live image with a kernel, initrd, filesystem.squashfs and the boot files for your firmware."/>
        <TextBox x:Name="IsoPathBox" Margin="0,16,10,0" Height="34" VerticalContentAlignment="Center"/>
        <StackPanel Orientation="Horizontal" Margin="0,10,0,0">
          <Button x:Name="BrowseIsoButton" Content="Browse..." Margin="0,0,0,0"/>
          <Button x:Name="ValidateIsoButton" Content="Validate image"/>
        </StackPanel>
        <TextBox x:Name="IsoDetailsBox" Margin="0,14,0,0" Height="250" IsReadOnly="True" TextWrapping="Wrap" VerticalScrollBarVisibility="Auto" FontFamily="Consolas" FontSize="12"/>
      </StackPanel>

      <StackPanel x:Name="PanelMode" Visibility="Collapsed">
        <TextBlock Text="Choose how to install" FontSize="24" FontWeight="Bold" Foreground="#fff6f0"/>
        <TextBlock Margin="0,10,0,0" Foreground="#c7d0df" Text="Both methods keep your existing Windows installation. AetherDeploy never formats a disk without your explicit confirmation."/>
        <Border Background="#171d23" BorderBrush="#252e36" BorderThickness="1" CornerRadius="10" Padding="16" Margin="0,16,0,0">
          <StackPanel>
            <RadioButton x:Name="ModeAdditional" Content="Install to an additional disk (recommended)" IsChecked="True" FontWeight="Bold"/>
            <TextBlock Margin="22,4,0,0" Foreground="#c7d0df" Text="Writes the hybrid AetherOS image to a separate HDD or SSD. Windows on the other disk is preserved. When you start from that disk, AetherOS boots and starts the graphical installer."/>
            <RadioButton x:Name="ModeMain" Content="Install to the main disk without USB (UEFI only, experimental)" Margin="0,16,0,4" FontWeight="Bold"/>
            <TextBlock Margin="22,4,0,0" Foreground="#c7d0df" Text="Copies the ISO to C:\AetherOS and creates a separate Windows Boot Manager entry that starts the AetherOS installer from the hard disk. Windows files and partitions are not changed. The installer itself asks for the target disk and erases it only after you confirm inside the installer."/>
          </StackPanel>
        </Border>
        <Border Background="#2b1f1a" BorderBrush="#7a4634" BorderThickness="1" CornerRadius="10" Padding="14" Margin="0,14,0,0">
          <TextBlock Foreground="#f3c7b6" Text="Warning: installing AetherOS erases the target disk or partition. Back up important files first. AetherDeploy can cancel before the irreversible step, but not after it starts."/>
        </Border>
      </StackPanel>

      <StackPanel x:Name="PanelAdditional" Visibility="Collapsed">
        <TextBlock Text="Install to an additional disk" FontSize="24" FontWeight="Bold" Foreground="#fff6f0"/>
        <TextBlock Margin="0,10,0,0" Foreground="#c7d0df" Text="Select a separate HDD or SSD. Disks that hold Windows or the running system are excluded. The selected disk will be overwritten completely by the AetherOS image."/>
        <StackPanel Orientation="Horizontal" Margin="0,14,0,0">
          <ComboBox x:Name="DiskCombo" Width="520"/>
          <Button x:Name="RefreshDisksButton" Content="Refresh"/>
        </StackPanel>
        <TextBlock x:Name="DiskInfo" Margin="0,8,0,0" Foreground="#c7d0df"/>
        <Border Background="#2b1f1a" BorderBrush="#7a4634" BorderThickness="1" CornerRadius="10" Padding="14" Margin="0,14,0,0">
          <StackPanel>
            <TextBlock FontWeight="Bold" Foreground="#f3c7b6" Text="ALL DATA ON THE SELECTED DISK WILL BE PERMANENTLY ERASED."/>
            <TextBlock Margin="0,6,0,0" Foreground="#f3c7b6" Text="Windows on other disks is not changed. If you are not sure which disk to choose, disconnect all other external drives and check the model and size below."/>
          </StackPanel>
        </Border>
        <CheckBox x:Name="ConfirmEraseCheck" Content="I understand that every partition and file on the selected disk will be erased."/>
        <TextBlock Margin="0,8,0,0" Foreground="#c7d0df" x:Name="ConfirmEraseLabel" Text="Type the confirmation text exactly:"/>
        <TextBox x:Name="ConfirmEraseBox" Width="320" HorizontalAlignment="Left" Margin="0,6,0,0" Height="32" VerticalContentAlignment="Center"/>
        <TextBlock x:Name="AdditionalStatus" Margin="0,10,0,0" Foreground="#f3c7b6"/>
      </StackPanel>

      <StackPanel x:Name="PanelMain" Visibility="Collapsed">
        <TextBlock Text="Install to the main disk without USB" FontSize="24" FontWeight="Bold" Foreground="#fff6f0"/>
        <TextBlock Margin="0,10,0,0" Foreground="#c7d0df" Text="AetherDeploy prepares a temporary boot environment on the Windows disk: it copies the AetherOS ISO to C:\AetherOS, adds GRUB modules to the EFI System Partition and creates a one-time Windows Boot Manager entry. Partitions and Windows files are not modified."/>
        <Border Background="#171d23" BorderBrush="#252e36" BorderThickness="1" CornerRadius="10" Padding="16" Margin="0,14,0,0">
          <StackPanel>
            <TextBlock Text="COMPATIBILITY" FontSize="10" FontWeight="Bold" Foreground="#89949e"/>
            <TextBlock x:Name="MainInfo" Margin="0,8,0,0" Foreground="#e8ebf2"/>
          </StackPanel>
        </Border>
        <CheckBox x:Name="MainConfirmCheck" Content="I understand that the computer will restart into the AetherOS installer, and that the installer will erase the target disk only after I confirm inside the installer."/>
        <Button x:Name="RemoveEnvButton" Content="Remove prepared boot environment" HorizontalAlignment="Left" Margin="0,12,0,0"/>
        <TextBlock x:Name="MainStatus" Margin="0,10,0,0" Foreground="#f3c7b6"/>
        <TextBlock Margin="0,10,0,0" Foreground="#89949e" Text="Experimental UEFI-only method. Secure Boot may need to be disabled if the firmware refuses the signed loader. Legacy BIOS computers must use the additional-disk method."/>
      </StackPanel>

      <StackPanel x:Name="PanelProgress" Visibility="Collapsed">
        <TextBlock x:Name="ProgressTitle" Text="Working..." FontSize="24" FontWeight="Bold" Foreground="#fff6f0"/>
        <TextBlock Margin="0,10,0,0" Foreground="#c7d0df" Text="Do not close this window and do not remove drives while the operation is running. Cancellation is possible only before the irreversible operation starts."/>
        <ProgressBar x:Name="ProgressBar" Margin="0,16,0,0" Height="18" Minimum="0" Maximum="100" Foreground="#e96f4b"/>
        <TextBox x:Name="LogBox" Margin="0,14,0,0" Height="310" IsReadOnly="True" TextWrapping="Wrap" VerticalScrollBarVisibility="Auto" FontFamily="Consolas" FontSize="12"/>
      </StackPanel>

      <StackPanel x:Name="PanelFinish" Visibility="Collapsed">
        <TextBlock x:Name="FinishTitle" Text="Ready" FontSize="24" FontWeight="Bold" Foreground="#fff6f0"/>
        <Border Background="#171d23" BorderBrush="#252e36" BorderThickness="1" CornerRadius="10" Padding="16" Margin="0,16,0,0">
          <StackPanel>
            <TextBlock x:Name="FinishDetails" Foreground="#e8ebf2"/>
          </StackPanel>
        </Border>
        <TextBlock Margin="0,14,0,0" Foreground="#89949e" Text="After the installation finishes, AetherOS First Boot Setup starts on the first login of the installed system."/>
        <StackPanel Orientation="Horizontal" Margin="0,16,0,0">
          <Button x:Name="RestartButton" Content="Restart computer" Style="{StaticResource AccentButton}" Margin="0,0,0,0"/>
          <Button x:Name="CloseFinishButton" Content="Close"/>
        </StackPanel>
      </StackPanel>
    </Grid>

    <Border Grid.Row="2" Background="#171d23" BorderBrush="#252e36" BorderThickness="0,1,0,0" Padding="20,10">
      <DockPanel>
        <StackPanel DockPanel.Dock="Right" Orientation="Horizontal">
          <Button x:Name="BackButton" Content="Back" Visibility="Collapsed"/>
          <Button x:Name="PrimaryButton" Content="Continue" Style="{StaticResource AccentButton}"/>
          <Button x:Name="CloseButton" Content="Close"/>
        </StackPanel>
        <TextBlock x:Name="FooterHint" VerticalAlignment="Center" Foreground="#89949e" FontSize="11" Text="AETHERDEPLOY  -  STEP 1 OF 4"/>
      </DockPanel>
    </Border>
  </Grid>
</Window>
'@

$reader = New-Object System.Xml.XmlNodeReader $xaml
$window = [Windows.Markup.XamlReader]::Load($reader)
$find = { param($name) $window.FindName($name) }

$panelWelcome = & $find "PanelWelcome"
$panelIso = & $find "PanelIso"
$panelMode = & $find "PanelMode"
$panelAdditional = & $find "PanelAdditional"
$panelMain = & $find "PanelMain"
$panelProgress = & $find "PanelProgress"
$panelFinish = & $find "PanelFinish"
$panels = @($panelWelcome, $panelIso, $panelMode, $panelAdditional, $panelMain, $panelProgress, $panelFinish)
$welcomeSummary = & $find "WelcomeSummary"
$isoPathBox = & $find "IsoPathBox"
$browseIsoButton = & $find "BrowseIsoButton"
$validateIsoButton = & $find "ValidateIsoButton"
$isoDetailsBox = & $find "IsoDetailsBox"
$modeAdditional = & $find "ModeAdditional"
$modeMain = & $find "ModeMain"
$diskCombo = & $find "DiskCombo"
$refreshDisksButton = & $find "RefreshDisksButton"
$diskInfo = & $find "DiskInfo"
$confirmEraseCheck = & $find "ConfirmEraseCheck"
$confirmEraseLabel = & $find "ConfirmEraseLabel"
$confirmEraseBox = & $find "ConfirmEraseBox"
$additionalStatus = & $find "AdditionalStatus"
$mainInfo = & $find "MainInfo"
$mainConfirmCheck = & $find "MainConfirmCheck"
$removeEnvButton = & $find "RemoveEnvButton"
$mainStatus = & $find "MainStatus"
$progressTitle = & $find "ProgressTitle"
$progressBar = & $find "ProgressBar"
$logBox = & $find "LogBox"
$finishTitle = & $find "FinishTitle"
$finishDetails = & $find "FinishDetails"
$restartButton = & $find "RestartButton"
$closeFinishButton = & $find "CloseFinishButton"
$footerHint = & $find "FooterHint"
$backButton = & $find "BackButton"
$primaryButton = & $find "PrimaryButton"
$closeButton = & $find "CloseButton"

$script:step = 0
$script:hardware = $null
$script:isoInfo = $null
$script:isoValidatedPath = ""
$script:diskMap = @{}
$script:workerProcess = $null
$script:timer = $null
$script:pendingMode = "AdditionalDisk"
$script:workerAfter = ""
$script:afterFailureStep = 2
$script:lastLogSize = 0

function Get-CheckText {
    param($Checks)
    $lines = @()
    foreach ($check in @($Checks)) {
        $tag = "[ OK ]"
        if ($check.Status -eq "Warning") { $tag = "[WARN]" }
        if ($check.Status -eq "Error") { $tag = "[FAIL]" }
        $lines += ("{0} {1}: {2}" -f $tag, $check.Name, $check.Detail)
    }
    return ($lines -join "`r`n")
}

function Show-Panel {
    param([int]$Index)
    $script:step = $Index
    for ($i = 0; $i -lt $panels.Count; $i++) {
        if ($i -eq $Index) { $panels[$i].Visibility = "Visible" } else { $panels[$i].Visibility = "Collapsed" }
    }
    $primaryButton.IsEnabled = $true
    $backButton.Visibility = "Collapsed"
    $backButton.IsEnabled = $true
    $primaryButton.Visibility = "Visible"
    switch ($Index) {
        0 { $footerHint.Text = "AETHERDEPLOY  -  WELCOME"; $primaryButton.Content = "Continue"; $backButton.Visibility = "Collapsed" }
        1 { $footerHint.Text = "AETHERDEPLOY  -  STEP 1 OF 4  -  IMAGE"; $primaryButton.Content = "Validate and continue"; $backButton.Visibility = "Visible" }
        2 { $footerHint.Text = "AETHERDEPLOY  -  STEP 2 OF 4  -  METHOD"; $primaryButton.Content = "Continue"; $backButton.Visibility = "Visible" }
        3 { $footerHint.Text = "AETHERDEPLOY  -  STEP 3 OF 4  -  TARGET DISK"; $primaryButton.Content = "Deploy to selected disk"; $backButton.Visibility = "Visible" }
        4 { $footerHint.Text = "AETHERDEPLOY  -  STEP 3 OF 4  -  MAIN DISK"; $primaryButton.Content = "Prepare and restart"; $backButton.Visibility = "Visible" }
        5 { $footerHint.Text = "AETHERDEPLOY  -  STEP 4 OF 4  -  WORKING"; $primaryButton.Visibility = "Collapsed"; $backButton.Visibility = "Collapsed" }
        6 { $footerHint.Text = "AETHERDEPLOY  -  DONE"; $primaryButton.Visibility = "Collapsed"; $backButton.Visibility = "Collapsed" }
    }
}

function Update-AdditionalState {
    $ok = $false
    $selected = $diskCombo.SelectedItem
    if ($selected -and $script:diskMap.ContainsKey([string]$selected)) {
        $disk = $script:diskMap[[string]$selected]
        $label = "Type the confirmation text exactly:  ERASE DISK {0}" -f $disk.Number
        $confirmEraseLabel.Text = $label
        $textOk = Test-ConfirmationText -DiskNumber $disk.Number -Text $confirmEraseBox.Text
        $checkOk = [bool]$confirmEraseCheck.IsChecked
        if ($textOk -and $checkOk) { $ok = $true }
        if ($ok) {
            $additionalStatus.Text = "Confirmation accepted. Select Deploy to selected disk to start the irreversible write."
        } elseif (-not $checkOk) {
            $additionalStatus.Text = "Tick the confirmation checkbox to enable the Deploy button."
        } else {
            $additionalStatus.Text = ("Type ERASE DISK {0} exactly to enable the Deploy button." -f $disk.Number)
        }
    } else {
        $additionalStatus.Text = "Select a target disk."
    }
    if ($script:step -eq 3) { $primaryButton.IsEnabled = $ok }
}

function Update-MainState {
    $ok = [bool]$mainConfirmCheck.IsChecked
    if ($script:step -eq 4) { $primaryButton.IsEnabled = $ok }
    if ($ok) {
        $mainStatus.Text = "Ready to prepare the boot environment. The next restart will show the AetherOS installer entry."
    } else {
        $mainStatus.Text = "Tick the confirmation checkbox to enable the Prepare and restart button."
    }
}

function Fill-Disks {
    $diskCombo.Items.Clear()
    $script:diskMap = @{}
    $eligible = @()
    foreach ($disk in @($script:hardware.Disks)) {
        if ($disk.IsSystem -or $disk.HasWindows) { continue }
        $label = "#{0}  {1}  ({2} GB, {3}, {4})" -f $disk.Number, $disk.FriendlyName, $disk.SizeGB, $disk.BusType, $disk.PartitionStyle
        $script:diskMap[$label] = $disk
        $diskCombo.Items.Add($label) | Out-Null
        $eligible += $disk
    }
    if ($eligible.Count -gt 0) {
        $diskCombo.SelectedIndex = 0
        $first = $eligible[0]
        $diskInfo.Text = ("Selected disk #{0}: {1}, {2} GB, {3}. Windows is not on this disk." -f $first.Number, $first.FriendlyName, $first.SizeGB, $first.BusType)
    } else {
        $diskInfo.Text = "No separate HDD or SSD was found. Connect a second disk, or use the main-disk method on UEFI."
    }
    Update-AdditionalState
}

function Refresh-HardwareAndIso {
    $script:hardware = Get-AetherDeployHardware
    if ($script:isoValidatedPath -and (Test-Path -LiteralPath $script:isoValidatedPath)) {
        try { $script:isoInfo = Get-AetherDeployIsoInfo -IsoPath $script:isoValidatedPath } catch { $script:isoInfo = $null }
    }
}

function Validate-Iso {
    param([switch]$Quiet)
    $path = $isoPathBox.Text.Trim().Trim('"')
    if (-not $path) {
        if (-not $Quiet) { $isoDetailsBox.Text = "Select an AetherOS ISO file first." }
        return $false
    }
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
        $isoDetailsBox.Text = ("File not found: {0}" -f $path)
        $isoValidatedPath = ""
        return $false
    }
    try {
        $iso = Get-AetherDeployIsoInfo -IsoPath $path
        $script:isoInfo = $iso
        $script:isoValidatedPath = (Resolve-Path -LiteralPath $path).Path
    } catch {
        $isoDetailsBox.Text = ("Could not read the image: {0}" -f $_.Exception.Message)
        return $false
    }
    $lines = @()
    $lines += ("Image: {0}" -f $script:isoValidatedPath)
    $lines += ("Size: {0} GB" -f [math]::Round([double]$iso.SizeBytes / 1GB, 2))
    $lines += ("Volume label: {0}" -f $iso.VolumeLabel)
    $lines += ("AetherOS live image: {0}" -f $iso.IsAetherOS)
    $lines += ("Live kernel: {0}" -f $iso.KernelFile)
    $lines += ("Live initrd: {0}" -f $iso.InitrdFile)
    $lines += ("filesystem.squashfs: {0}" -f $iso.HasSquashfs)
    $lines += ("UEFI x64 boot file: {0}" -f $iso.HasUefiX64)
    $lines += ("UEFI arm64 boot file: {0}" -f $iso.HasUefiArm64)
    $lines += ("Legacy BIOS boot files: {0}" -f $iso.HasBios)
    if ($iso.Errors -and $iso.Errors.Count -gt 0) {
        $lines += ""
        $lines += "Problems:"
        foreach ($errorText in $iso.Errors) { $lines += (" - " + $errorText) }
    }
    if ($iso.HasUefiArm64 -and -not $iso.HasUefiX64) {
        $lines += ""
        $lines += "This looks like an ARM64 image. AetherDeploy works with amd64 AetherOS images on Windows PCs."
    }
    $isoDetailsBox.Text = ($lines -join "`r`n")
    return [bool]$iso.IsAetherOS
}

function Start-Worker {
    param([string]$Action, [hashtable]$Arguments)
    $log = Join-Path $env:TEMP ("aetherdeploy-{0}.log" -f $Action)
    $progress = Join-Path $env:TEMP ("aetherdeploy-{0}.progress" -f $Action)
    Remove-Item -LiteralPath $log -Force -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $progress -Force -ErrorAction SilentlyContinue
    $workerArgs = @("-WorkerAction", $Action, "-LogPath", ('"' + $log + '"'), "-ProgressPath", ('"' + $progress + '"'))
    foreach ($key in $Arguments.Keys) {
        $workerArgs += ("-" + $key)
        $workerArgs += ('"' + ([string]$Arguments[$key]).Replace('"', '') + '"')
    }
    $script:logFile = $log
    $script:progressFile = $progress
    $script:lastLogSize = 0
    $logBox.Text = ""
    $progressBar.Value = 0
    if ($script:launcherIsExe) {
        $workerFile = $script:launcherPath
        $workerCommandLine = ($workerArgs -join " ")
    } else {
        $workerFile = "powershell.exe"
        $scriptArgs = @("-NoProfile", "-ExecutionPolicy", "Bypass", "-File", ('"' + $script:launcherPath + '"')) + $workerArgs
        $workerCommandLine = ($scriptArgs -join " ")
    }
    $script:workerProcess = Start-Process -FilePath $workerFile -ArgumentList $workerCommandLine -PassThru -WindowStyle Hidden
}

function Start-Timer {
    $script:timer = New-Object System.Windows.Threading.DispatcherTimer
    $script:timer.Interval = [TimeSpan]::FromMilliseconds(300)
    $script:timer.add_Tick({
        try {
            if ($script:logFile -and (Test-Path -LiteralPath $script:logFile)) {
                $text = Get-Content -LiteralPath $script:logFile -Raw -ErrorAction SilentlyContinue
                if ($text -and $text.Length -ne $script:lastLogSize) {
                    $logBox.Text = $text
                    $script:lastLogSize = $text.Length
                    $logBox.ScrollToEnd()
                }
            }
            if ($script:progressFile -and (Test-Path -LiteralPath $script:progressFile)) {
                $line = Get-Content -LiteralPath $script:progressFile -ErrorAction SilentlyContinue | Select-Object -First 1
                if ($line -and $line.StartsWith("PROGRESS:")) {
                    $value = 0
                    [int]::TryParse($line.Substring(9), [ref]$value) | Out-Null
                    if ($value -ge 0 -and $value -le 100) { $script:progressBar.Value = $value }
                }
            }
            if ($script:workerProcess -and $script:workerProcess.HasExited) {
                $code = $script:workerProcess.ExitCode
                $script:workerProcess = $null
                $script:timer.Stop()
                $after = $script:workerAfter
                if ($code -eq 0) {
                    if ($after -eq "DeployDisk") {
                        $script:progressBar.Value = 100
                        $finishTitle.Text = "AetherOS image is ready on the disk"
                        $finishDetails.Text = "The bootable AetherOS image was written to the selected disk. Windows on the other disk was not changed.`r`n`r`nRestart the computer, open the firmware boot menu (for example F12, F11, Esc or F9), choose the disk you prepared, and continue in the AetherOS Graphical Installer.`r`n`r`nKeep your Windows installation media or recovery options in case you want to change the boot order later."
                        $restartButton.Visibility = "Visible"
                    } else {
                        $script:progressBar.Value = 100
                        $finishTitle.Text = "AetherOS boot environment is prepared"
                        $finishDetails.Text = "AetherDeploy copied the image to C:\AetherOS, added GRUB files to the EFI System Partition and created a one-time Windows Boot Manager entry. Windows files and partitions were not changed.`r`n`r`nSelect Restart computer to start the AetherOS Graphical Installer. Inside the installer choose the target disk and confirm the installation. When installation finishes, AetherOS First Boot Setup starts on the first login of the installed system."
                        $restartButton.Visibility = "Visible"
                    }
                    Show-Panel 6
                } else {
                    if ($after -eq "DeployDisk") { $script:afterFailureStep = 3 } else { $script:afterFailureStep = 4 }
                    Show-Panel 5
                    $progressTitle.Text = "Operation failed"
                    $footerHint.Text = "AETHERDEPLOY  -  OPERATION FAILED"
                    $primaryButton.Visibility = "Visible"
                    $primaryButton.Content = "Back to options"
                    $primaryButton.IsEnabled = $true
                    if ($after -eq "DeployDisk") { $additionalStatus.Text = "The write failed. Review the log below, check the disk and try again." }
                    else { $mainStatus.Text = "Preparing the boot environment failed. Review the log below and try again." }
                }
            }
        } catch {
            # Keep polling; transient file locks should not stop the GUI.
        }
    })
    $script:timer.Start()
}

$browseIsoButton.add_Click({
    $dialog = New-Object System.Windows.Forms.OpenFileDialog
    $dialog.Title = "Select an AetherOS ISO image"
    $dialog.Filter = "ISO images (*.iso)|*.iso|All files (*.*)|*.*"
    if ($dialog.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {
        $isoPathBox.Text = $dialog.FileName
        Validate-Iso | Out-Null
    }
})
$validateIsoButton.add_Click({ Validate-Iso | Out-Null })
$isoPathBox.add_TextChanged({ $script:isoValidatedPath = "" })
$refreshDisksButton.add_Click({ Refresh-HardwareAndIso; Fill-Disks })
$diskCombo.add_SelectionChanged({
    if ($diskCombo.SelectedItem -and $script:diskMap.ContainsKey([string]$diskCombo.SelectedItem)) {
        $d = $script:diskMap[[string]$diskCombo.SelectedItem]
        $diskInfo.Text = ("Selected disk #{0}: {1}, {2} GB, {3}. Windows is not on this disk." -f $d.Number, $d.FriendlyName, $d.SizeGB, $d.BusType)
    }
    Update-AdditionalState
})
$confirmEraseCheck.add_Click({ Update-AdditionalState })
$confirmEraseBox.add_TextChanged({ Update-AdditionalState })
$mainConfirmCheck.add_Click({ Update-MainState })

$closeButton.add_Click({ $window.Close() })
$closeFinishButton.add_Click({ $window.Close() })
$backButton.add_Click({
    if ($script:step -eq 1) { Show-Panel 0 }
    elseif ($script:step -eq 2) { Show-Panel 1 }
    elseif ($script:step -eq 3 -or $script:step -eq 4) { Show-Panel 2 }
})
$restartButton.add_Click({
    try {
        Restart-Computer -Force
    } catch {
        [System.Windows.MessageBox]::Show(("Could not restart automatically: {0}" -f $_.Exception.Message), "AetherDeploy") | Out-Null
    }
})
$removeEnvButton.add_Click({
    try {
        $onLog = { param($line) $mainStatus.Text = $line }
        $removed = Remove-AetherDeployEnvironment -OnLog $onLog
        if ($removed) { $mainStatus.Text = "The prepared boot environment was removed. Windows is unchanged." }
        else { $mainStatus.Text = "No prepared boot environment was found." }
    } catch {
        $mainStatus.Text = ("Could not remove the environment: {0}" -f $_.Exception.Message)
    }
    Refresh-HardwareAndIso
})

$primaryButton.add_Click({
    switch ($script:step) {
        0 {
            Refresh-HardwareAndIso
            $h = $script:hardware
            $secure = "not applicable"
            if ($h.IsUefi -and $h.SecureBootKnown) { $secure = [string]$h.SecureBoot }
            $welcomeSummary.Text = ("Firmware: {0}`r`nSecure Boot: {1}`r`nMemory: {2} GB`r`nWindows disk: {3}`r`nFree space on {4}: {5} GB`r`nDetected disks: {6}" -f $h.Firmware, $secure, $h.RamGB, $h.SystemDiskSummary, $env:SystemDrive, $h.SystemDriveFreeGB, @($h.Disks).Count)
            Show-Panel 1
        }
        1 {
            if (Validate-Iso) {
                if (-not $script:isoInfo.HasUefiX64) {
                    $isoDetailsBox.Text = $isoDetailsBox.Text + "`r`n`r`nThis image has no EFI x64 loader. AetherDeploy needs an amd64 AetherOS ISO with UEFI and BIOS boot files."
                    return
                }
                Show-Panel 2
            } else {
                if (-not $script:isoValidatedPath) { $isoDetailsBox.Text = "Select a valid AetherOS ISO file before continuing." }
            }
        }
        2 {
            Refresh-HardwareAndIso
            if ($modeMain.IsChecked) {
                $script:pendingMode = "MainDisk"
                $checks = Test-AetherDeployCompatibility -Hardware $script:hardware -Iso $script:isoInfo -Mode "MainDisk" -TargetDisk -1
                $passed = Test-AetherDeployChecksPassed -Checks $checks
                $mainInfo.Text = Get-CheckText -Checks $checks
                $mainConfirmCheck.IsChecked = $false
                $mainStatus.Text = ""
                $primaryButton.IsEnabled = $false
                if (-not $passed) { $mainStatus.Text = "Fix the failed checks before continuing. On Legacy BIOS use the additional-disk method." }
                $state = Read-AetherDeployState
                if ($state) { $removeEnvButton.Visibility = "Visible" } else { $removeEnvButton.Visibility = "Collapsed" }
                Show-Panel 4
                Update-MainState
                if (-not $passed) { $primaryButton.IsEnabled = $false }
            } else {
                $script:pendingMode = "AdditionalDisk"
                $checks = Test-AetherDeployCompatibility -Hardware $script:hardware -Iso $script:isoInfo -Mode "AdditionalDisk" -TargetDisk -1
                $passed = Test-AetherDeployChecksPassed -Checks $checks
                if (-not $passed) {
                    $isoDetailsBox.Text = $isoDetailsBox.Text + "`r`n`r`nCompatibility check failed:`r`n" + (Get-CheckText -Checks $checks)
                    Show-Panel 1
                    return
                }
                Fill-Disks
                $confirmEraseCheck.IsChecked = $false
                $confirmEraseBox.Text = ""
                Show-Panel 3
                Update-AdditionalState
            }
        }
        3 {
            $selected = $diskCombo.SelectedItem
            if (-not $selected -or -not $script:diskMap.ContainsKey([string]$selected)) { return }
            $disk = $script:diskMap[[string]$selected]
            if (-not (Test-ConfirmationText -DiskNumber $disk.Number -Text $confirmEraseBox.Text) -or -not $confirmEraseCheck.IsChecked) { return }
            $checks = Test-AetherDeployCompatibility -Hardware $script:hardware -Iso $script:isoInfo -Mode "AdditionalDisk" -TargetDisk $disk.Number
            if (-not (Test-AetherDeployChecksPassed -Checks $checks)) {
                $additionalStatus.Text = "Compatibility check failed: " + (Get-CheckText -Checks $checks)
                return
            }
            $script:workerAfter = "DeployDisk"
            $script:step = 3
            Show-Panel 5
            $progressTitle.Text = ("Writing AetherOS to disk #{0}..." -f $disk.Number)
            $script:progressBar.Value = 0
            Start-Worker -Action "DeployDisk" -Arguments @{ IsoPath = $script:isoValidatedPath; DiskNumber = $disk.Number }
            Start-Timer
        }
        5 {
            $target = $script:afterFailureStep
            if ($target -eq 3) { Show-Panel 3; Update-AdditionalState }
            elseif ($target -eq 4) { Show-Panel 4; Update-MainState }
            else { Show-Panel 2 }
        }
        4 {
            $checks = Test-AetherDeployCompatibility -Hardware $script:hardware -Iso $script:isoInfo -Mode "MainDisk" -TargetDisk -1
            if (-not (Test-AetherDeployChecksPassed -Checks $checks)) { $mainStatus.Text = "Compatibility check failed."; return }
            if (-not $mainConfirmCheck.IsChecked) { return }
            $script:workerAfter = "PrepareUefi"
            $script:step = 4
            Show-Panel 5
            $progressTitle.Text = "Preparing the AetherOS boot environment..."
            $script:progressBar.Value = 0
            Start-Worker -Action "PrepareUefi" -Arguments @{ IsoPath = $script:isoValidatedPath }
            Start-Timer
        }
    }
})

$window.add_Loaded({
    Refresh-HardwareAndIso
    Show-Panel 0
})
$window.add_Closing({
    if ($script:workerProcess -and -not $script:workerProcess.HasExited) {
        [System.Windows.MessageBox]::Show("AetherDeploy is still working. Wait until the operation finishes before closing the window.", "AetherDeploy") | Out-Null
        $_.Cancel = $true
    }
})

$window.ShowDialog() | Out-Null
