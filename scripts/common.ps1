$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
Set-Location -LiteralPath (Split-Path $PSScriptRoot -Parent)
function Invoke-Checked {
    param([string]$Program, [string[]]$Options)
    & $Program @Options
    if ($LASTEXITCODE -ne 0) { throw "$Program failed ($LASTEXITCODE)" }
}
function Find-Wix {
    foreach ($path in @("$env:LOCALAPPDATA\tauri\WixTools314","$env:WIX\bin","C:\Program Files (x86)\WiX Toolset v3.14\bin")) {
        if ((Test-Path -LiteralPath "$path\candle.exe") -and (Test-Path -LiteralPath "$path\light.exe")) { return $path }
    }
    return (Split-Path (Get-Command candle.exe -ErrorAction Stop).Source)
}
