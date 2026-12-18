. "$PSScriptRoot\common.ps1"
$dir = Join-Path $PWD '.work\web'
$exe = Join-Path $dir 'doto-local.exe'
$url = 'http://127.0.0.1:14731/'
if (!(Test-Path -LiteralPath $exe)) { & "$PSScriptRoot\build.ps1" -Web }
$server = Start-Process -FilePath $exe -ArgumentList '--web' -WorkingDirectory $dir -WindowStyle Hidden -PassThru
for ($i = 0; $i -lt 50; $i++) {
    Start-Sleep -Milliseconds 200
    if ($server.HasExited) { throw 'Không thể khởi động web. Kiểm tra cổng 14731.' }
    try {
        $response = Invoke-WebRequest -Uri $url -UseBasicParsing -TimeoutSec 2
        if ($response.StatusCode -eq 200) {
            "DoTo web $url (PID $($server.Id))"
            return
        }
    } catch { continue }
}
throw 'Máy chủ chưa sẵn sàng.'
