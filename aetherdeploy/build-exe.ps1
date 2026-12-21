#requires -Version 5.1
<#
    Build AetherDeploy.exe from AetherDeploy.ps1 and lib\AetherDeploy.Core.ps1.
    The core library is inlined into one script, then PS2EXE (from the
    PowerShell Gallery) compiles it into a 64-bit Windows GUI executable that
    asks for Administrator rights. All text in this file is ASCII.
#>
param(
    [string]$OutputPath = "",
    [string]$Version = "2.2.0"
)

$ErrorActionPreference = "Stop"
$scriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$corePath = Join-Path $scriptDir "lib\AetherDeploy.Core.ps1"
$mainPath = Join-Path $scriptDir "AetherDeploy.ps1"
if (-not $OutputPath) { $OutputPath = Join-Path $scriptDir "AetherDeploy.exe" }

$core = Get-Content -LiteralPath $corePath -Raw
$main = Get-Content -LiteralPath $mainPath -Raw

# The param() block must stay at the top of the script. Split the main script
# into its header/param part and the body, then place the core library between
# them so the compiled executable does not need lib\ next to it.
$headerPattern = '(?s)^#requires -Version 5\.1\s*<#.*?#>\s*param\((.*?)\r?\n\)\s*'
if ($main -notmatch $headerPattern) {
    throw "Could not find the param block in AetherDeploy.ps1"
}
$paramBlock = "param(" + $Matches[1] + "`r`n)"
$mainBody = $main -replace $headerPattern, ''

$bundled = "#requires -Version 5.1`r`n" + $paramBlock + "`r`n" + $core + "`r`n`r`n" + $mainBody
$tempFile = Join-Path ([System.IO.Path]::GetTempPath()) ("AetherDeploy-bundle-{0}.ps1" -f [guid]::NewGuid().ToString("N"))
try {
    Set-Content -LiteralPath $tempFile -Value $bundled -Encoding UTF8

    $tokens = $null
    $errors = $null
    $null = [System.Management.Automation.Language.Parser]::ParseFile($tempFile, [ref]$tokens, [ref]$errors)
    if ($errors.Count -gt 0) {
        foreach ($parseError in $errors) { Write-Host ("Bundle error: {0}" -f $parseError.Message) }
        throw "The bundled AetherDeploy script has syntax errors."
    }

    if (-not (Get-Module -ListAvailable -Name ps2exe)) {
        Install-Module -Name ps2exe -Scope CurrentUser -Force -AllowClobber
    }
    Import-Module ps2exe -ErrorAction Stop

    $fileVersion = $Version
    if ($Version -match '^\d+\.\d+\.\d+$') { $fileVersion = $Version + ".0" }
    Invoke-PS2EXE -InputFile $tempFile -OutputFile $OutputPath `
        -noConsole -STA -x64 -requireAdmin -noOutput -supportOS `
        -title "AetherDeploy" -product "AetherDeploy" -company "AetherOS" `
        -description "AetherOS Installer for Windows" -version $fileVersion
    if (-not (Test-Path -LiteralPath $OutputPath -PathType Leaf)) {
        throw "PS2EXE did not create $OutputPath"
    }
    $size = (Get-Item -LiteralPath $OutputPath).Length
    if ($size -lt 1024) { throw "The generated $OutputPath is too small." }
    Write-Host ("Built {0} ({1} bytes)" -f $OutputPath, $size)
} finally {
    Remove-Item -LiteralPath $tempFile -Force -ErrorAction SilentlyContinue
}
