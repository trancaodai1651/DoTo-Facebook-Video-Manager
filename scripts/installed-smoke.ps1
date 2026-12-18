param([Parameter(Mandatory=$true)][ValidateSet('msi','nsis')][string]$Package)
. "$PSScriptRoot\common.ps1"
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or $env:RUNNER_OS -ne 'Windows') {
    throw 'Installation tests require a disposable GitHub-hosted Windows runner.'
}
function Invoke-SetupProcess {
    param([string]$Program,[string]$Options)
    $process = Start-Process -FilePath $Program -ArgumentList $Options -WindowStyle Hidden -Wait -PassThru
    if ($process.ExitCode -ne 0) { throw "Installer failed ($($process.ExitCode))" }
}
$root = "$env:LOCALAPPDATA\Programs\DoTo Facebook Video Manager"
$msi = (Resolve-Path -LiteralPath 'release\DoTo-Facebook-Video-Manager.msi').Path
$setup = (Resolve-Path -LiteralPath 'release\DoTo-Facebook-Video-Manager-Setup.exe').Path
if ($Package -eq 'nsis') { $root = Join-Path $env:RUNNER_TEMP "doto-nsis-$([guid]::NewGuid())" }
if (Test-Path -LiteralPath $root) { throw 'Expected a clean installation directory.' }
if ($Package -eq 'msi') {
    Invoke-SetupProcess msiexec.exe "/i ""$msi"" /qn /norestart"
} else {
    Invoke-SetupProcess $setup "/S /D=$root"
}
$exe = Join-Path $root 'doto-facebook-video-manager.exe'
try {
    if (!(Test-Path -LiteralPath $exe -PathType Leaf)) { throw "Installed executable missing ($Package)" }
    & "$PSScriptRoot\runtime-smoke.ps1" -Executable $exe
} finally {
    if ($Package -eq 'msi') {
        Invoke-SetupProcess msiexec.exe "/x ""$msi"" /qn /norestart"
    } else {
        Invoke-SetupProcess (Join-Path $root 'uninstall.exe') '/S'
    }
    for ($i=0; $i -lt 30 -and (Test-Path -LiteralPath $exe); $i++) { Start-Sleep -Seconds 1 }
    if (Test-Path -LiteralPath $exe) { throw "Executable still present after uninstall ($Package)" }
}
"PASS: $Package installation, native startup and uninstall"
