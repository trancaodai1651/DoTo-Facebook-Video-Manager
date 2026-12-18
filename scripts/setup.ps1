. "$PSScriptRoot\common.ps1"
foreach ($name in @('node','npm.cmd','cargo','rustup')) {Get-Command $name -ErrorAction Stop | Out-Null}
Invoke-Checked rustup @('component','add','rustfmt','clippy')
Invoke-Checked npm.cmd @('ci','--no-audit','--no-fund')
Invoke-Checked npm.cmd @('exec','--','playwright','install','chromium')
Invoke-Checked cargo @('fetch','--locked','--manifest-path','src-tauri/Cargo.toml')
Find-Wix
