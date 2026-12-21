param([switch]$Web)
. "$PSScriptRoot\common.ps1"
if ($Web) {
    Invoke-Checked npm.cmd @('run', 'build')
    Invoke-Checked cargo @('build','--manifest-path','src-tauri/Cargo.toml','--locked','--features','localhost')
    $dir = New-Item -ItemType Directory -Path '.work\web' -Force
    Copy-Item -LiteralPath 'dist\index.html','dist\assets' -Destination $dir.FullName -Recurse -Force
    Copy-Item -LiteralPath 'src-tauri\target\debug\doto-facebook-video-manager.exe' -Destination (Join-Path $dir.FullName 'doto-local.exe') -Force
    Copy-Item -LiteralPath 'scripts\open-web.cmd' -Destination $dir.FullName -Force
    return
}
New-Item -ItemType Directory -Force release | Out-Null
$buildArgs = @('run','tauri','--','build','--bundles','nsis')
if ($env:DOTO_UPDATE_PUBKEY) {
    Invoke-Checked node @('scripts/updater.mjs','config','windows')
    $buildArgs += @('--config',(Resolve-Path '.work/updater.json').Path)
}
Invoke-Checked npm.cmd ($buildArgs + @('--','--locked'))
$app = Get-Content -LiteralPath 'src-tauri\tauri.conf.json' -Raw | ConvertFrom-Json
Copy-Item -LiteralPath "src-tauri\target\release\bundle\nsis\$($app.productName)_$($app.version)_x64-setup.exe" -Destination 'release\DoTo-Facebook-Video-Manager-Setup.exe' -Force
& "$PSScriptRoot\msi.ps1"
$installers = @('DoTo-Facebook-Video-Manager-Setup.exe','DoTo-Facebook-Video-Manager.msi')
if ($env:DOTO_UPDATE_PUBKEY) {
    $signKey = $env:TAURI_SIGNING_PRIVATE_KEY
    $signKeyPath = $env:TAURI_SIGNING_PRIVATE_KEY_PATH
    try {
        if ([IO.File]::Exists($signKey)) {
            $env:TAURI_SIGNING_PRIVATE_KEY_PATH = (Resolve-Path -LiteralPath $signKey).Path
            $env:TAURI_SIGNING_PRIVATE_KEY = $null
        }
        foreach ($file in $installers) {
            Invoke-Checked npm.cmd @('run','tauri','--','signer','sign','--app-version',$app.version,"release/$file")
        }
    } finally {
        $env:TAURI_SIGNING_PRIVATE_KEY = $signKey
        $env:TAURI_SIGNING_PRIVATE_KEY_PATH = $signKeyPath
    }
}
$lines = foreach ($file in $installers) {
    $hash = Get-FileHash -LiteralPath "release\$file" -Algorithm SHA256
    "$($hash.Hash.ToLowerInvariant())  $file"
}
$lines | Set-Content -LiteralPath 'release\SHA256SUMS.txt' -Encoding ascii
