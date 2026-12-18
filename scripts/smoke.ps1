. "$PSScriptRoot\common.ps1"
$wix = Find-Wix
Invoke-Checked python @('tests/installer.py',"$wix\dark.exe")
