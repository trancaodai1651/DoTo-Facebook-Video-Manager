param([Parameter(Mandatory=$true)][ValidateSet('nsis','msi')][string]$Package, [switch]$PrepareOnly, [switch]$UseInstalledBaseline, [switch]$NativeUi)
. "$PSScriptRoot\common.ps1"
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or $env:RUNNER_OS -ne 'Windows') {
    throw 'Use a disposable GitHub-hosted Windows runner.'
}
$base = 'https://github.com/trancaodai1651/DoTo-Facebook-Video-Manager/releases/download'
$temp = (New-Item -Path (Join-Path $env:RUNNER_TEMP ('doto-upgrade-' + [Guid]::NewGuid())) -ItemType Directory).FullName
$setup = if ($Package -eq 'msi') { 'DoTo-Facebook-Video-Manager.msi' } else { 'DoTo-Facebook-Video-Manager-Setup.exe' }
$download = Join-Path $temp $setup
if ($Package -eq 'msi') {
    $root = Join-Path $env:LOCALAPPDATA 'Programs\DoTo Facebook Video Manager'
} else {
    $root = Join-Path $temp 'installed'
}
if (!$UseInstalledBaseline) {
    if (Test-Path -LiteralPath $root) { throw 'Expected a clean installation path' }
    Invoke-WebRequest -Uri "$base/v1.1.6/$setup" -OutFile $download
    if ($Package -eq 'msi') {
        $installer = Start-Process -FilePath msiexec.exe -ArgumentList "/i `"$download`" /qn /norestart" -WindowStyle Hidden -Wait -PassThru
    } else {
        $installer = Start-Process -FilePath $download -ArgumentList "/S /D=$root" -WindowStyle Hidden -Wait -PassThru
    }
    if ($installer.ExitCode -notin @(0, 3010)) { throw "Baseline installer failed ($($installer.ExitCode))" }
}
$exe = Join-Path $root 'doto-facebook-video-manager.exe'
if ((Get-Item -LiteralPath $exe).VersionInfo.ProductVersion -ne '1.1.6') { throw 'Wrong baseline version' }
if ($PrepareOnly) { return }
if (!$NativeUi) { $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-address=127.0.0.1 --remote-debugging-port=9366' }
$appLog = Join-Path $temp 'app.log'
try {
    $old = Start-Process -FilePath $exe -WindowStyle Hidden -PassThru -RedirectStandardError $appLog
    if ($NativeUi) {
        Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
        $button = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::NameProperty,'Cập nhật')
        $isButton = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty,[Windows.Automation.ControlType]::Button)
        $criteria = [Windows.Automation.AndCondition]::new($button,$isButton)
        $until = [DateTime]::UtcNow.AddSeconds(45)
        do {
            Start-Sleep -Milliseconds 700
            $old.Refresh()
            $update = $null
            if ($old.MainWindowHandle -ne 0) {
                $appWindow = [Windows.Automation.AutomationElement]::FromHandle($old.MainWindowHandle)
                $update = $appWindow.FindFirst([Windows.Automation.TreeScope]::Descendants,$criteria)
            }
        } until ($update -or $old.HasExited -or [DateTime]::UtcNow -ge $until)
        if (!$update) { throw 'Cập nhật did not appear in the app accessibility tree' }
        $update.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
        'Clicked Cập nhật for public release 1.1.7 through Windows UI Automation'
    } else {
        Invoke-Checked node @('tests/public-upgrade.mjs')
    }
    if (!$old.WaitForExit(30000)) { throw 'Baseline app did not exit into the update installer' }
    $deadline = [DateTime]::UtcNow.AddSeconds(35)
    do {
        $file = Get-Item -LiteralPath $exe -ErrorAction SilentlyContinue
        if ($file -and $file.VersionInfo.ProductVersion -eq '1.1.7') {
            "PASS: installed 1.1.6 $Package downloaded and installed 1.1.7 through the Cập nhật button"
            return
        }
        Start-Sleep -Seconds 2
    } while ([DateTime]::UtcNow -lt $deadline)
    Get-WinEvent -FilterHashtable @{ LogName = 'Application'; ProviderName = 'MsiInstaller'; StartTime = $old.StartTime } -ErrorAction SilentlyContinue |
        Select-Object -First 10 Id, Message | Format-List
    throw 'Installer did not produce version 1.1.7'
} finally {
    if (Test-Path -LiteralPath $appLog) { Get-Content -LiteralPath $appLog -Tail 10 }
    if (!$NativeUi) { Remove-Item -LiteralPath Env:\WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS }
}
