. "$PSScriptRoot\common.ps1"
foreach ($name in @('typecheck','lint','test','build','ui')) { Invoke-Checked npm.cmd @('run',$name) }
$manifest = 'src-tauri/Cargo.toml'
Invoke-Checked cargo @('fmt','--manifest-path',$manifest,'--check')
Invoke-Checked cargo @('clippy','--manifest-path',$manifest,'--all-targets','--locked','--','-D','warnings')
Invoke-Checked cargo @('test','--manifest-path',$manifest,'--locked','--','--nocapture')
