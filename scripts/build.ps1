. "$PSScriptRoot\common.ps1"
New-Item -ItemType Directory -Force release | Out-Null
Invoke-Checked npm.cmd @('run','tauri','--','build','--bundles','nsis','--','--locked')
$app = Get-Content -LiteralPath 'src-tauri\tauri.conf.json' -Raw | ConvertFrom-Json
Copy-Item -LiteralPath "src-tauri\target\release\bundle\nsis\$($app.productName)_$($app.version)_x64-setup.exe" -Destination 'release\DoTo-Facebook-Video-Manager-Setup.exe' -Force
& "$PSScriptRoot\msi.ps1"
$lines = foreach ($file in @('DoTo-Facebook-Video-Manager-Setup.exe','DoTo-Facebook-Video-Manager.msi')) {
    $hash = Get-FileHash -LiteralPath "release\$file" -Algorithm SHA256
    "$($hash.Hash.ToLowerInvariant())  $file"
}
$lines | Set-Content -LiteralPath 'release\SHA256SUMS.txt' -Encoding ascii
