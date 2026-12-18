param([string]$Executable='src-tauri\target\release\doto-facebook-video-manager.exe')
. "$PSScriptRoot\common.ps1"
$path = (Resolve-Path -LiteralPath $Executable).Path
if (Get-Process -Name 'doto-facebook-video-manager' -ErrorAction SilentlyContinue) {throw 'Close DoTo before running this test.'}
$process = Start-Process -FilePath $path -WindowStyle Hidden -ArgumentList '--self-test' -PassThru -RedirectStandardError "$PWD\.work\runtime.log"
$handle = $process.Handle
if (!$process.WaitForExit(60000)) { $process.Kill(); throw 'Startup timed out' }
if ($process.ExitCode -ne 0 -or !(Select-String -LiteralPath .work/runtime.log -SimpleMatch 'React ready' -Quiet)) { Get-Content .work/runtime.log -Tail 8; throw "Runtime failed: $($process.ExitCode)" }
'PASS: native WebView2, SQLite and React dashboard'
