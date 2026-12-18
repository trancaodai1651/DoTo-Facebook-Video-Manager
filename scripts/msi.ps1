. "$PSScriptRoot\common.ps1"
$wix = Find-Wix
New-Item -ItemType Directory -Force release,.work | Out-Null
Invoke-Checked "$wix\candle.exe" @('-nologo','-arch','x64','-out','.work\installer.wixobj','scripts\installer.wxs')
Invoke-Checked "$wix\light.exe" @('-nologo','-sval','-out','release\DoTo-Facebook-Video-Manager.msi','-pdbout','.work\installer.wixpdb','.work\installer.wixobj')
