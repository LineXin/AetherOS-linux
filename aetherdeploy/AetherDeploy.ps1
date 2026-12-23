#requires -Version 5.1
<#
    AetherDeploy - install AetherOS from Windows without a USB stick.
    GUI: WPF with a Material 3 inspired dark theme. Core logic: lib\AetherDeploy.Core.ps1.
    Worker mode (-WorkerAction) runs destructive or long operations in a child
    process so the window stays responsive and progress can be shown.
    All text in this file is ASCII so Windows PowerShell 5.1 reads it correctly.
#>
param(
    [string]$WorkerAction = "",
    [string]$IsoPath = "",
    [int]$DiskNumber = -1,
    [string]$LogPath = "",
    [string]$ProgressPath = "",
    [string]$Desktop = "",
    [string]$DestinationDirectory = ""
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

function Write-SharedText {
    param([string]$Path, [string]$Text, [switch]$Append)
    if (-not $Path) { return }
    $bytes = [System.Text.Encoding]::UTF8.GetBytes($Text)
    for ($attempt = 0; $attempt -lt 25; $attempt++) {
        $stream = $null
        try {
            $mode = [System.IO.FileMode]::Create
            if ($Append) { $mode = [System.IO.FileMode]::Append }
            $share = [System.IO.FileShare]::ReadWrite -bor [System.IO.FileShare]::Delete
            $stream = New-Object System.IO.FileStream($Path, $mode, [System.IO.FileAccess]::Write, $share)
            $stream.Write($bytes, 0, $bytes.Length)
            $stream.Flush()
            $stream.Dispose()
            $stream = $null
            return
        } catch {
            if ($stream) { try { $stream.Dispose() } catch { } }
            Start-Sleep -Milliseconds 40
        }
    }
}

function Write-WorkerLog {
    param([string]$Path, [string]$Text)
    if ($Path) {
        Write-SharedText -Path $Path -Text (("[{0}] {1}`r`n" -f (Get-Date -Format "HH:mm:ss"), $Text)) -Append
    }
}

function Set-WorkerProgress {
    param([string]$Path, [string[]]$Lines)
    if (-not $Path) { return }
    Write-SharedText -Path $Path -Text (($Lines -join "`r`n") + "`r`n")
}

$script:lastProgressPercent = -1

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
                    if ($percent -gt 100) { $percent = 100 }
                    if ($percent -ne $script:lastProgressPercent) {
                        $script:lastProgressPercent = $percent
                        Set-WorkerProgress -Path $ProgressPath -Lines @(("PROGRESS:{0}" -f $percent))
                    }
                }
            }
            $result = Write-AetherDeployRawIso -IsoPath $IsoPath -DiskNumber $DiskNumber -OnProgress $progress
            Write-WorkerLog -Path $LogPath -Text ("Wrote {0} bytes to disk {1}." -f $result.BytesWritten, $result.DiskNumber)
            Set-WorkerProgress -Path $ProgressPath -Lines @("PROGRESS:100")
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
            Set-WorkerProgress -Path $ProgressPath -Lines @("PROGRESS:100")
            Write-WorkerLog -Path $LogPath -Text ("Prepared boot entry {0}." -f $state.Guid)
            exit 0
        }
        elseif ($WorkerAction -eq "RemoveUefi") {
            $onLog = { param($line) Write-WorkerLog -Path $LogPath -Text $line }
            $removed = Remove-AetherDeployEnvironment -OnLog $onLog
            if ($removed) { exit 0 } else { Write-WorkerLog -Path $LogPath -Text "No prepared environment was found."; exit 0 }
        }
        elseif ($WorkerAction -eq "DownloadIso") {
            if (-not $Desktop) { throw "DownloadIso needs Desktop." }
            $progress = {
                param($written, $total)
                if ($ProgressPath -and $total -gt 0) {
                    $percent = [int][math]::Floor(($written * 100.0) / $total)
                    if ($percent -gt 100) { $percent = 100 }
                    if ($percent -ne $script:lastProgressPercent) {
                        $script:lastProgressPercent = $percent
                        Set-WorkerProgress -Path $ProgressPath -Lines @(("PROGRESS:{0}" -f $percent))
                    }
                }
            }
            $onLog = { param($line) Write-WorkerLog -Path $LogPath -Text $line }
            $destination = $DestinationDirectory
            $result = Save-AetherDeployIsoDownload -Edition $Desktop -DestinationDirectory $destination -OnLog $onLog -OnProgress $progress
            Set-WorkerProgress -Path $ProgressPath -Lines @("PROGRESS:100", ("ISO:{0}" -f $result.IsoPath))
            Write-WorkerLog -Path $LogPath -Text ("Downloaded {0}" -f $result.IsoPath)
            exit 0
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
        Width="960" Height="820" MinWidth="880" MinHeight="720"
        WindowStartupLocation="CenterScreen" Background="#131110" Foreground="#EAE1DC"
        FontFamily="Segoe UI" FontSize="13">
  <Window.Resources>
    <Style x:Key="M3BaseButton" TargetType="Button">
      <Setter Property="Foreground" Value="#EAE1DC"/>
      <Setter Property="Background" Value="#2A2623"/>
      <Setter Property="BorderBrush" Value="#4A423E"/>
      <Setter Property="BorderThickness" Value="1"/>
      <Setter Property="Padding" Value="20,10"/>
      <Setter Property="MinHeight" Value="40"/>
      <Setter Property="Margin" Value="8,0,0,0"/>
      <Setter Property="FontSize" Value="13"/>
      <Setter Property="FontWeight" Value="SemiBold"/>
      <Setter Property="Cursor" Value="Hand"/>
      <Setter Property="Template">
        <Setter.Value>
          <ControlTemplate TargetType="Button">
            <Border x:Name="Surface" Background="{TemplateBinding Background}" BorderBrush="{TemplateBinding BorderBrush}" BorderThickness="{TemplateBinding BorderThickness}" CornerRadius="20" Padding="{TemplateBinding Padding}">
              <ContentPresenter HorizontalAlignment="Center" VerticalAlignment="Center"/>
            </Border>
            <ControlTemplate.Triggers>
              <Trigger Property="IsMouseOver" Value="True">
                <Setter TargetName="Surface" Property="Opacity" Value="0.9"/>
              </Trigger>
              <Trigger Property="IsPressed" Value="True">
                <Setter TargetName="Surface" Property="Opacity" Value="0.78"/>
              </Trigger>
              <Trigger Property="IsEnabled" Value="False">
                <Setter TargetName="Surface" Property="Opacity" Value="0.38"/>
              </Trigger>
            </ControlTemplate.Triggers>
          </ControlTemplate>
        </Setter.Value>
      </Setter>
    </Style>
    <Style TargetType="Button" BasedOn="{StaticResource M3BaseButton}"/>
    <Style x:Key="AccentButton" TargetType="Button" BasedOn="{StaticResource M3BaseButton}">
      <Setter Property="Background" Value="#FFB59B"/>
      <Setter Property="Foreground" Value="#4A1808"/>
      <Setter Property="BorderThickness" Value="0"/>
      <Setter Property="FontWeight" Value="Bold"/>
    </Style>
    <Style x:Key="TonalButton" TargetType="Button" BasedOn="{StaticResource M3BaseButton}">
      <Setter Property="Background" Value="#4A3F3A"/>
      <Setter Property="Foreground" Value="#F2DFD8"/>
      <Setter Property="BorderThickness" Value="0"/>
    </Style>
    <Style TargetType="TextBox">
      <Setter Property="Background" Value="#2A2623"/>
      <Setter Property="Foreground" Value="#EAE1DC"/>
      <Setter Property="BorderBrush" Value="#4A423E"/>
      <Setter Property="BorderThickness" Value="1"/>
      <Setter Property="Padding" Value="14,10"/>
      <Setter Property="CaretBrush" Value="#FFB59B"/>
      <Setter Property="SelectionBrush" Value="#7A3419"/>
      <Setter Property="FontSize" Value="13"/>
      <Setter Property="Template">
        <Setter.Value>
          <ControlTemplate TargetType="TextBox">
            <Border x:Name="FieldSurface" Background="{TemplateBinding Background}" BorderBrush="{TemplateBinding BorderBrush}" BorderThickness="{TemplateBinding BorderThickness}" CornerRadius="12" Padding="{TemplateBinding Padding}">
              <ScrollViewer x:Name="PART_ContentHost" Focusable="False" HorizontalScrollBarVisibility="Hidden" VerticalScrollBarVisibility="Hidden" VerticalAlignment="Center"/>
            </Border>
            <ControlTemplate.Triggers>
              <Trigger Property="IsKeyboardFocused" Value="True">
                <Setter TargetName="FieldSurface" Property="BorderBrush" Value="#FFB59B"/>
              </Trigger>
            </ControlTemplate.Triggers>
          </ControlTemplate>
        </Setter.Value>
      </Setter>
    </Style>
    <Style x:Key="LogBox" TargetType="TextBox">
      <Setter Property="Background" Value="#1B1917"/>
      <Setter Property="Foreground" Value="#EAE1DC"/>
      <Setter Property="BorderBrush" Value="#3A3430"/>
      <Setter Property="BorderThickness" Value="1"/>
      <Setter Property="Padding" Value="12,10"/>
      <Setter Property="FontFamily" Value="Consolas"/>
      <Setter Property="FontSize" Value="12"/>
      <Setter Property="Template">
        <Setter.Value>
          <ControlTemplate TargetType="TextBox">
            <Border Background="{TemplateBinding Background}" BorderBrush="{TemplateBinding BorderBrush}" BorderThickness="{TemplateBinding BorderThickness}" CornerRadius="12" Padding="{TemplateBinding Padding}">
              <ScrollViewer x:Name="PART_ContentHost" Focusable="False" HorizontalScrollBarVisibility="Disabled" VerticalScrollBarVisibility="Auto"/>
            </Border>
          </ControlTemplate>
        </Setter.Value>
      </Setter>
    </Style>
    <Style x:Key="M3ComboItem" TargetType="ComboBoxItem">
      <Setter Property="Foreground" Value="#EAE1DC"/>
      <Setter Property="Background" Value="#2A2623"/>
      <Setter Property="Padding" Value="12,9"/>
      <Setter Property="FontSize" Value="13"/>
      <Setter Property="TextElement.Foreground" Value="#EAE1DC"/>
      <Setter Property="Template">
        <Setter.Value>
          <ControlTemplate TargetType="ComboBoxItem">
            <Border x:Name="ItemSurface" Background="{TemplateBinding Background}" CornerRadius="8" Margin="4,2" Padding="{TemplateBinding Padding}">
              <ContentPresenter VerticalAlignment="Center" TextElement.Foreground="{TemplateBinding Foreground}"/>
            </Border>
            <ControlTemplate.Triggers>
              <Trigger Property="IsHighlighted" Value="True">
                <Setter TargetName="ItemSurface" Property="Background" Value="#4A3F3A"/>
              </Trigger>
              <Trigger Property="IsSelected" Value="True">
                <Setter TargetName="ItemSurface" Property="Background" Value="#5A3121"/>
              </Trigger>
            </ControlTemplate.Triggers>
          </ControlTemplate>
        </Setter.Value>
      </Setter>
    </Style>
    <Style TargetType="ComboBox">
      <Setter Property="Foreground" Value="#EAE1DC"/>
      <Setter Property="Background" Value="#2A2623"/>
      <Setter Property="BorderBrush" Value="#4A423E"/>
      <Setter Property="BorderThickness" Value="1"/>
      <Setter Property="Padding" Value="14,10"/>
      <Setter Property="MinHeight" Value="42"/>
      <Setter Property="FontSize" Value="13"/>
      <Setter Property="Margin" Value="0,4,0,4"/>
      <Setter Property="ItemContainerStyle" Value="{StaticResource M3ComboItem}"/>
      <Setter Property="Template">
        <Setter.Value>
          <ControlTemplate TargetType="ComboBox">
            <Grid>
              <ToggleButton x:Name="DropDownToggle" Focusable="False" ClickMode="Press"
                  IsChecked="{Binding IsDropDownOpen, Mode=TwoWay, RelativeSource={RelativeSource TemplatedParent}}">
                <ToggleButton.Template>
                  <ControlTemplate TargetType="ToggleButton">
                    <Border x:Name="Surface" Background="#2A2623" BorderBrush="#4A423E" BorderThickness="1" CornerRadius="12">
                      <Grid Background="Transparent">
                        <Grid.ColumnDefinitions>
                          <ColumnDefinition Width="*"/>
                          <ColumnDefinition Width="Auto"/>
                        </Grid.ColumnDefinitions>
                        <Path Grid.Column="1" Data="M 0 0 L 4 4 L 8 0" Stroke="#C9B8B0" StrokeThickness="1.5" VerticalAlignment="Center" Margin="10,0,14,0"/>
                      </Grid>
                    </Border>
                    <ControlTemplate.Triggers>
                      <Trigger Property="IsMouseOver" Value="True">
                        <Setter TargetName="Surface" Property="BorderBrush" Value="#FFB59B"/>
                      </Trigger>
                      <Trigger Property="IsChecked" Value="True">
                        <Setter TargetName="Surface" Property="BorderBrush" Value="#FFB59B"/>
                      </Trigger>
                    </ControlTemplate.Triggers>
                  </ControlTemplate>
                </ToggleButton.Template>
              </ToggleButton>
              <ContentPresenter IsHitTestVisible="False" Margin="14,0,40,0" VerticalAlignment="Center" HorizontalAlignment="Left"
                  Content="{TemplateBinding SelectionBoxItem}"
                  ContentTemplate="{TemplateBinding SelectionBoxItemTemplate}"
                  ContentTemplateSelector="{TemplateBinding ItemTemplateSelector}"
                  ContentStringFormat="{TemplateBinding SelectionBoxItemStringFormat}"
                  TextElement.Foreground="#EAE1DC"/>
              <Popup x:Name="PART_Popup" Placement="Bottom" IsOpen="{TemplateBinding IsDropDownOpen}" AllowsTransparency="True" Focusable="False" PopupAnimation="Fade">
                <Border Background="#2A2623" BorderBrush="#4A423E" BorderThickness="1" CornerRadius="12" Padding="0,4" Margin="0,6,0,0"
                    MinWidth="{TemplateBinding ActualWidth}" MaxHeight="{TemplateBinding MaxDropDownHeight}">
                  <ScrollViewer VerticalScrollBarVisibility="Auto">
                    <ItemsPresenter KeyboardNavigation.DirectionalNavigation="Contained"/>
                  </ScrollViewer>
                </Border>
              </Popup>
            </Grid>
          </ControlTemplate>
        </Setter.Value>
      </Setter>
    </Style>
    <Style TargetType="CheckBox">
      <Setter Property="Foreground" Value="#EAE1DC"/>
      <Setter Property="Margin" Value="0,12,0,4"/>
    </Style>
    <Style TargetType="RadioButton">
      <Setter Property="Foreground" Value="#EAE1DC"/>
      <Setter Property="Margin" Value="0,10,0,4"/>
      <Setter Property="FontWeight" Value="SemiBold"/>
    </Style>
    <Style TargetType="ProgressBar">
      <Setter Property="Height" Value="10"/>
      <Setter Property="Foreground" Value="#FFB59B"/>
      <Setter Property="Background" Value="#3A3430"/>
      <Setter Property="BorderThickness" Value="0"/>
      <Setter Property="Template">
        <Setter.Value>
          <ControlTemplate TargetType="ProgressBar">
            <Grid>
              <Border x:Name="PART_Track" Background="{TemplateBinding Background}" CornerRadius="5"/>
              <Border x:Name="PART_Indicator" Background="{TemplateBinding Foreground}" CornerRadius="5" HorizontalAlignment="Left"/>
            </Grid>
          </ControlTemplate>
        </Setter.Value>
      </Setter>
    </Style>
    <Style TargetType="TextBlock">
      <Setter Property="TextWrapping" Value="Wrap"/>
    </Style>
    <Style x:Key="Card" TargetType="Border">
      <Setter Property="Background" Value="#1E1B19"/>
      <Setter Property="BorderBrush" Value="#332E2B"/>
      <Setter Property="BorderThickness" Value="1"/>
      <Setter Property="CornerRadius" Value="20"/>
      <Setter Property="Padding" Value="20"/>
    </Style>
    <Style x:Key="Caption" TargetType="TextBlock">
      <Setter Property="FontSize" Value="11"/>
      <Setter Property="FontWeight" Value="SemiBold"/>
      <Setter Property="Foreground" Value="#C9B8B0"/>
      <Setter Property="TextWrapping" Value="Wrap"/>
    </Style>
    <Style x:Key="BodyText" TargetType="TextBlock">
      <Setter Property="Foreground" Value="#D2C4BD"/>
      <Setter Property="TextWrapping" Value="Wrap"/>
    </Style>
    <Style x:Key="PageTitle" TargetType="TextBlock">
      <Setter Property="FontSize" Value="26"/>
      <Setter Property="FontWeight" Value="SemiBold"/>
      <Setter Property="Foreground" Value="#F5EDE8"/>
      <Setter Property="TextWrapping" Value="Wrap"/>
    </Style>
  </Window.Resources>
  <Grid>
    <Grid.RowDefinitions>
      <RowDefinition Height="Auto"/>
      <RowDefinition Height="*"/>
      <RowDefinition Height="Auto"/>
    </Grid.RowDefinitions>

    <Border Grid.Row="0" Background="#1B1917" BorderBrush="#332E2B" BorderThickness="0,0,0,1" Padding="28,18">
      <StackPanel Orientation="Horizontal">
        <Border Background="#FFB59B" CornerRadius="16" Width="48" Height="48">
          <TextBlock Text="A" FontSize="24" FontWeight="Bold" Foreground="#3F1407" HorizontalAlignment="Center" VerticalAlignment="Center"/>
        </Border>
        <StackPanel Margin="14,0,0,0" VerticalAlignment="Center">
          <TextBlock Text="AetherDeploy" FontSize="20" FontWeight="SemiBold" Foreground="#F5EDE8"/>
          <TextBlock Text="AETHEROS INSTALLER FOR WINDOWS" FontSize="11" FontWeight="SemiBold" Foreground="#C9B8B0"/>
        </StackPanel>
      </StackPanel>
    </Border>

    <Grid Grid.Row="1" Margin="28,20,28,12">
      <StackPanel x:Name="PanelWelcome">
        <TextBlock Style="{StaticResource PageTitle}" Text="Install AetherOS without a USB stick"/>
        <TextBlock Margin="0,10,0,0" Style="{StaticResource BodyText}" Text="AetherDeploy prepares a bootable AetherOS installer on this Windows computer. Choose a method, review the checks and confirm before anything is written."/>
        <StackPanel Orientation="Horizontal" Margin="0,14,0,0">
          <Border Background="#2A2522" CornerRadius="14" Padding="12,6" Margin="0,0,8,0">
            <TextBlock FontSize="11" Foreground="#E6DDD8" Text="No USB stick"/>
          </Border>
          <Border Background="#2A2522" CornerRadius="14" Padding="12,6" Margin="0,0,8,0">
            <TextBlock FontSize="11" Foreground="#E6DDD8" Text="Windows stays intact"/>
          </Border>
          <Border Background="#2A2522" CornerRadius="14" Padding="12,6" Margin="0,0,8,0">
            <TextBlock FontSize="11" Foreground="#E6DDD8" Text="Confirmation first"/>
          </Border>
        </StackPanel>
        <Border Style="{StaticResource Card}" Margin="0,18,0,0">
          <StackPanel>
            <TextBlock Style="{StaticResource Caption}" Text="THIS COMPUTER"/>
            <TextBlock x:Name="WelcomeSummary" Margin="0,10,0,0" Foreground="#EAE1DC"/>
          </StackPanel>
        </Border>
        <Border Style="{StaticResource Card}" Margin="0,12,0,0">
          <StackPanel>
            <TextBlock Style="{StaticResource Caption}" Text="TWO METHODS"/>
            <TextBlock Margin="0,10,0,0" Style="{StaticResource BodyText}" Text="1. Additional disk: writes the AetherOS image to a separate HDD or SSD. Windows on the other disk is not touched. Strong confirmation is required."/>
            <TextBlock Margin="0,8,0,0" Style="{StaticResource BodyText}" Text="2. Main disk (UEFI only, experimental): copies the ISO to C:\AetherOS, adds a temporary boot entry and starts the AetherOS installer on the next restart. Partitions are not changed by AetherDeploy."/>
          </StackPanel>
        </Border>
      </StackPanel>

      <StackPanel x:Name="PanelIso" Visibility="Collapsed">
        <TextBlock Style="{StaticResource PageTitle}" Text="Select the AetherOS image"/>
        <TextBlock Margin="0,10,0,0" Style="{StaticResource BodyText}" Text="Download an image from the official GitHub release, or choose an AetherOS ISO file that is already on this computer. AetherDeploy checks that it is an AetherOS live image with a kernel, initrd, filesystem.squashfs and the boot files for your firmware."/>
        <Border Style="{StaticResource Card}" Margin="0,16,0,0">
          <StackPanel>
            <TextBlock Style="{StaticResource Caption}" Text="DOWNLOAD FROM GITHUB RELEASE"/>
            <TextBlock Margin="0,10,0,0" Style="{StaticResource BodyText}" Text="Choose a desktop and download the latest AetherOS image directly from the official GitHub release. The file is saved to your Downloads\AetherOS folder and its SHA256 checksum is verified."/>
            <StackPanel Orientation="Horizontal" Margin="0,12,0,0">
              <ComboBox x:Name="DownloadDesktopCombo" Width="300" Margin="0"/>
              <Button x:Name="DownloadButton" Content="Download image" Style="{StaticResource AccentButton}"/>
            </StackPanel>
            <TextBlock x:Name="DownloadHint" Margin="0,10,0,0" FontSize="11" Foreground="#A99B95" Text="Requires an internet connection. Source: github.com/LineXin/AetherOS-linux/releases"/>
          </StackPanel>
        </Border>
        <TextBlock Style="{StaticResource Caption}" Margin="0,18,0,0" Text="OR SELECT A LOCAL IMAGE"/>
        <TextBox x:Name="IsoPathBox" Margin="0,8,0,0" Height="42" VerticalContentAlignment="Center"/>
        <StackPanel Orientation="Horizontal" Margin="0,12,0,0">
          <Button x:Name="BrowseIsoButton" Content="Browse..." Margin="0,0,0,0"/>
          <Button x:Name="ValidateIsoButton" Content="Validate image" Style="{StaticResource TonalButton}"/>
        </StackPanel>
        <TextBox x:Name="IsoDetailsBox" Style="{StaticResource LogBox}" Margin="0,14,0,0" Height="190" IsReadOnly="True"/>
      </StackPanel>

      <StackPanel x:Name="PanelMode" Visibility="Collapsed">
        <TextBlock Style="{StaticResource PageTitle}" Text="Choose how to install"/>
        <TextBlock Margin="0,10,0,0" Style="{StaticResource BodyText}" Text="Both methods keep your existing Windows installation. AetherDeploy never formats a disk without your explicit confirmation."/>
        <Border Style="{StaticResource Card}" Margin="0,16,0,0">
          <StackPanel>
            <RadioButton x:Name="ModeAdditional" Content="Install to an additional disk (recommended)" IsChecked="True" FontWeight="SemiBold"/>
            <TextBlock Margin="22,4,0,0" Style="{StaticResource BodyText}" Text="Writes the hybrid AetherOS image to a separate HDD or SSD. Windows on the other disk is preserved. When you start from that disk, AetherOS boots and starts the graphical installer."/>
            <RadioButton x:Name="ModeMain" Content="Install to the main disk without USB (UEFI only, experimental)" Margin="0,16,0,4" FontWeight="SemiBold"/>
            <TextBlock Margin="22,4,0,0" Style="{StaticResource BodyText}" Text="Copies the ISO to C:\AetherOS and creates a separate Windows Boot Manager entry that starts the AetherOS installer from the hard disk. Windows files and partitions are not changed. The installer itself asks for the target disk and erases it only after you confirm inside the installer."/>
          </StackPanel>
        </Border>
        <Border Background="#3A1B16" BorderBrush="#8C4A3F" BorderThickness="1" CornerRadius="16" Padding="16" Margin="0,14,0,0">
          <TextBlock Foreground="#FFDAD6" Text="Warning: installing AetherOS erases the target disk or partition. Back up important files first. AetherDeploy can cancel before the irreversible step, but not after it starts."/>
        </Border>
      </StackPanel>

      <StackPanel x:Name="PanelAdditional" Visibility="Collapsed">
        <TextBlock Style="{StaticResource PageTitle}" Text="Install to an additional disk"/>
        <TextBlock Margin="0,10,0,0" Style="{StaticResource BodyText}" Text="Select a separate HDD or SSD. Disks that hold Windows or the running system are excluded. The selected disk will be overwritten completely by the AetherOS image."/>
        <StackPanel Orientation="Horizontal" Margin="0,14,0,0">
          <ComboBox x:Name="DiskCombo" Width="560" Margin="0"/>
          <Button x:Name="RefreshDisksButton" Content="Refresh" Style="{StaticResource TonalButton}"/>
        </StackPanel>
        <TextBlock x:Name="DiskInfo" Margin="0,8,0,0" Style="{StaticResource BodyText}"/>
        <Border Background="#3A1B16" BorderBrush="#8C4A3F" BorderThickness="1" CornerRadius="16" Padding="16" Margin="0,14,0,0">
          <StackPanel>
            <TextBlock FontWeight="SemiBold" Foreground="#FFDAD6" Text="ALL DATA ON THE SELECTED DISK WILL BE PERMANENTLY ERASED."/>
            <TextBlock Margin="0,6,0,0" Foreground="#FFDAD6" Text="Windows on other disks is not changed. If you are not sure which disk to choose, disconnect all other external drives and check the model and size below."/>
          </StackPanel>
        </Border>
        <CheckBox x:Name="ConfirmEraseCheck" Content="I understand that every partition and file on the selected disk will be erased."/>
        <TextBlock Margin="0,8,0,0" Style="{StaticResource BodyText}" x:Name="ConfirmEraseLabel" Text="Type the confirmation text exactly:"/>
        <TextBox x:Name="ConfirmEraseBox" Width="340" HorizontalAlignment="Left" Margin="0,8,0,0" Height="42" VerticalContentAlignment="Center"/>
        <TextBlock x:Name="AdditionalStatus" Margin="0,10,0,0" Foreground="#FFB4AB"/>
      </StackPanel>

      <StackPanel x:Name="PanelMain" Visibility="Collapsed">
        <TextBlock Style="{StaticResource PageTitle}" Text="Install to the main disk without USB"/>
        <TextBlock Margin="0,10,0,0" Style="{StaticResource BodyText}" Text="AetherDeploy prepares a temporary boot environment on the Windows disk: it copies the AetherOS ISO to C:\AetherOS, adds GRUB modules to the EFI System Partition and creates a one-time Windows Boot Manager entry. Partitions and Windows files are not modified."/>
        <Border Style="{StaticResource Card}" Margin="0,14,0,0">
          <StackPanel>
            <TextBlock Style="{StaticResource Caption}" Text="COMPATIBILITY"/>
            <TextBlock x:Name="MainInfo" Margin="0,10,0,0" Foreground="#EAE1DC"/>
          </StackPanel>
        </Border>
        <CheckBox x:Name="MainConfirmCheck" Content="I understand that the computer will restart into the AetherOS installer, and that the installer will erase the target disk only after I confirm inside the installer."/>
        <Button x:Name="RemoveEnvButton" Content="Remove prepared boot environment" HorizontalAlignment="Left" Margin="0,12,0,0" Style="{StaticResource TonalButton}"/>
        <TextBlock x:Name="MainStatus" Margin="0,10,0,0" Foreground="#FFB4AB"/>
        <TextBlock Margin="0,10,0,0" Foreground="#A99B95" FontSize="11" Text="Experimental UEFI-only method. Secure Boot may need to be disabled if the firmware refuses the signed loader. Legacy BIOS computers must use the additional-disk method."/>
      </StackPanel>

      <StackPanel x:Name="PanelProgress" Visibility="Collapsed">
        <TextBlock x:Name="ProgressTitle" Style="{StaticResource PageTitle}" Text="Working..."/>
        <TextBlock Margin="0,10,0,0" Style="{StaticResource BodyText}" Text="Do not close this window and do not remove drives while the operation is running. Cancellation is possible only before the irreversible operation starts."/>
        <ProgressBar x:Name="ProgressBar" Margin="0,18,0,0" Minimum="0" Maximum="100"/>
        <Button x:Name="CancelDownloadButton" Content="Cancel download" HorizontalAlignment="Left" Margin="0,12,0,0" Style="{StaticResource TonalButton}" Visibility="Collapsed"/>
        <TextBox x:Name="LogBox" Style="{StaticResource LogBox}" Margin="0,14,0,0" Height="330" IsReadOnly="True"/>
      </StackPanel>

      <StackPanel x:Name="PanelFinish" Visibility="Collapsed">
        <TextBlock x:Name="FinishTitle" Style="{StaticResource PageTitle}" Text="Ready"/>
        <Border Style="{StaticResource Card}" Margin="0,16,0,0">
          <StackPanel>
            <TextBlock x:Name="FinishDetails" Foreground="#EAE1DC"/>
          </StackPanel>
        </Border>
        <TextBlock Margin="0,14,0,0" Foreground="#A99B95" FontSize="11" Text="After the installation finishes, AetherOS First Boot Setup starts on the first login of the installed system."/>
        <StackPanel Orientation="Horizontal" Margin="0,18,0,0">
          <Button x:Name="RestartButton" Content="Restart computer" Style="{StaticResource AccentButton}" Margin="0,0,0,0"/>
          <Button x:Name="CloseFinishButton" Content="Close" Style="{StaticResource TonalButton}"/>
        </StackPanel>
      </StackPanel>
    </Grid>

    <Border Grid.Row="2" Background="#1B1917" BorderBrush="#332E2B" BorderThickness="0,1,0,0" Padding="28,14">
      <DockPanel>
        <StackPanel DockPanel.Dock="Right" Orientation="Horizontal">
          <Button x:Name="BackButton" Content="Back" Visibility="Collapsed"/>
          <Button x:Name="PrimaryButton" Content="Continue" Style="{StaticResource AccentButton}"/>
          <Button x:Name="CloseButton" Content="Close" Style="{StaticResource TonalButton}"/>
        </StackPanel>
        <TextBlock x:Name="FooterHint" VerticalAlignment="Center" Foreground="#A99B95" FontSize="11" FontWeight="SemiBold" Text="AETHERDEPLOY  -  STEP 1 OF 4"/>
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
$downloadDesktopCombo = & $find "DownloadDesktopCombo"
$downloadButton = & $find "DownloadButton"
$downloadHint = & $find "DownloadHint"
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
$cancelDownloadButton = & $find "CancelDownloadButton"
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
$script:desktopEditionMap = @{}
$script:workerProcess = $null
$script:timer = $null
$script:pendingMode = "AdditionalDisk"
$script:workerAfter = ""
$script:afterFailureStep = 2
$script:lastLogSize = 0
$script:downloadedIsoPath = ""
$script:cancelRequested = $false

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
    $cancelDownloadButton.Visibility = "Collapsed"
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
    $script:downloadedIsoPath = ""
    $script:cancelRequested = $false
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

function Read-SharedText {
    param([string]$Path)
    if (-not $Path) { return $null }
    $stream = $null
    $reader = $null
    try {
        $share = [System.IO.FileShare]::ReadWrite -bor [System.IO.FileShare]::Delete
        $stream = New-Object System.IO.FileStream($Path, [System.IO.FileMode]::Open, [System.IO.FileAccess]::Read, $share)
        $reader = New-Object System.IO.StreamReader($stream, [System.Text.Encoding]::UTF8, $true)
        return $reader.ReadToEnd()
    } catch {
        return $null
    } finally {
        if ($reader) { try { $reader.Dispose() } catch { } }
        if ($stream) { try { $stream.Dispose() } catch { } }
    }
}

function Start-Timer {
    $script:timer = New-Object System.Windows.Threading.DispatcherTimer
    $script:timer.Interval = [TimeSpan]::FromMilliseconds(300)
    $script:timer.add_Tick({
        try {
            if ($script:logFile) {
                $text = Read-SharedText -Path $script:logFile
                if ($text -and $text.Length -ne $script:lastLogSize) {
                    $logBox.Text = $text
                    $script:lastLogSize = $text.Length
                    $logBox.ScrollToEnd()
                }
            }
            if ($script:progressFile) {
                $progressText = Read-SharedText -Path $script:progressFile
                $lines = @()
                if ($progressText) { $lines = @($progressText -split "\r?\n") }
                $value = -1
                foreach ($line in $lines) {
                    if ($line -match '^PROGRESS:(\d+)$') { $value = [int]$Matches[1] }
                    elseif ($line -match '^ISO:(.+)$') { $script:downloadedIsoPath = $Matches[1] }
                }
                if ($value -ge 0 -and $value -le 100) { $script:progressBar.Value = $value }
            }
            if ($script:workerProcess -and $script:workerProcess.HasExited) {
                $code = $script:workerProcess.ExitCode
                $script:workerProcess = $null
                $script:timer.Stop()
                if ($script:progressFile) {
                    $lastProgressText = Read-SharedText -Path $script:progressFile
                    $lastLines = @()
                    if ($lastProgressText) { $lastLines = @($lastProgressText -split "\r?\n") }
                    foreach ($line in $lastLines) {
                        if ($line -match '^ISO:(.+)$') { $script:downloadedIsoPath = $Matches[1] }
                    }
                }
                $after = $script:workerAfter
                $wasCancelled = $script:cancelRequested
                $script:cancelRequested = $false
                $cancelDownloadButton.Visibility = "Collapsed"
                if ($wasCancelled) {
                    $script:progressBar.Value = 0
                    Show-Panel 1
                    $isoDetailsBox.Text = "Download cancelled. Choose an image or start the download again."
                } elseif ($code -eq 0) {
                    if ($after -eq "DownloadIso") {
                        $script:progressBar.Value = 100
                        $downloaded = $script:downloadedIsoPath
                        Show-Panel 1
                        if ($downloaded -and (Test-Path -LiteralPath $downloaded)) {
                            $isoPathBox.Text = $downloaded
                            $script:isoValidatedPath = ""
                            $valid = Validate-Iso
                            if ($valid) {
                                $isoDetailsBox.Text = $isoDetailsBox.Text + "`r`n`r`nImage downloaded from the GitHub release. Review the details and select Validate and continue."
                            }
                        } else {
                            $isoDetailsBox.Text = "The download finished, but the saved ISO file was not found."
                        }
                    } elseif ($after -eq "DeployDisk") {
                        $script:progressBar.Value = 100
                        $finishTitle.Text = "AetherOS image is ready on the disk"
                        $finishDetails.Text = "The bootable AetherOS image was written to the selected disk. Windows on the other disk was not changed.`r`n`r`nRestart the computer, open the firmware boot menu (for example F12, F11, Esc or F9), choose the disk you prepared, and continue in the AetherOS Graphical Installer.`r`n`r`nKeep your Windows installation media or recovery options in case you want to change the boot order later."
                        $restartButton.Visibility = "Visible"
                        Show-Panel 6
                    } else {
                        $script:progressBar.Value = 100
                        $finishTitle.Text = "AetherOS boot environment is prepared"
                        $finishDetails.Text = "AetherDeploy copied the image to C:\AetherOS, added GRUB files to the EFI System Partition and created a one-time Windows Boot Manager entry. Windows files and partitions were not changed.`r`n`r`nSelect Restart computer to start the AetherOS Graphical Installer. Inside the installer choose the target disk and confirm the installation. When installation finishes, AetherOS First Boot Setup starts on the first login of the installed system."
                        $restartButton.Visibility = "Visible"
                        Show-Panel 6
                    }
                } else {
                    if ($after -eq "DeployDisk") { $script:afterFailureStep = 3 }
                    elseif ($after -eq "DownloadIso") { $script:afterFailureStep = 1 }
                    else { $script:afterFailureStep = 4 }
                    Show-Panel 5
                    $progressTitle.Text = "Operation failed"
                    $footerHint.Text = "AETHERDEPLOY  -  OPERATION FAILED"
                    $primaryButton.Visibility = "Visible"
                    $primaryButton.Content = "Back to options"
                    $primaryButton.IsEnabled = $true
                    if ($after -eq "DeployDisk") { $additionalStatus.Text = "The write failed. Review the log below, check the disk and try again." }
                    elseif ($after -eq "DownloadIso") { $isoDetailsBox.Text = "The download failed. Review the log below and try again." }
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

$downloadButton.add_Click({
    $selected = $downloadDesktopCombo.SelectedItem
    if (-not $selected -or -not $script:desktopEditionMap.ContainsKey([string]$selected)) { return }
    $editionCode = $script:desktopEditionMap[[string]$selected]
    $script:workerAfter = "DownloadIso"
    Show-Panel 5
    $progressTitle.Text = ("Downloading AetherOS {0} from GitHub..." -f $editionCode)
    $footerHint.Text = "AETHERDEPLOY  -  GITHUB DOWNLOAD"
    $script:progressBar.Value = 0
    $cancelDownloadButton.Visibility = "Visible"
    $cancelDownloadButton.IsEnabled = $true
    try {
        Start-Worker -Action "DownloadIso" -Arguments @{ Desktop = $editionCode }
        Start-Timer
    } catch {
        Show-Panel 1
        $isoDetailsBox.Text = ("Could not start the download worker: {0}" -f $_.Exception.Message)
    }
})

$cancelDownloadButton.add_Click({
    if ($script:workerProcess -and -not $script:workerProcess.HasExited) {
        $script:cancelRequested = $true
        $cancelDownloadButton.IsEnabled = $false
        try { Stop-Process -Id $script:workerProcess.Id -Force -ErrorAction SilentlyContinue } catch { }
    }
})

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
            elseif ($target -eq 1) { Show-Panel 1 }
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
    $script:desktopEditionMap = @{}
    $downloadDesktopCombo.Items.Clear()
    foreach ($choice in @(Get-AetherDeployDesktopChoices)) {
        $downloadDesktopCombo.Items.Add($choice.Label) | Out-Null
        $script:desktopEditionMap[$choice.Label] = $choice.Edition
    }
    $downloadDesktopCombo.SelectedIndex = 0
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
