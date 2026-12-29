# Choose "Exit and restore normal settings" from the GreenAnt tray icon before running this.
if (Get-Process GreenAnt -ErrorAction SilentlyContinue) { throw 'GreenAnt is still running. Exit it from its tray icon first.' }
Remove-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' 'GreenAnt' -ErrorAction SilentlyContinue
Remove-Item (Join-Path ([Environment]::GetFolderPath('Programs')) 'GreenAnt Control Centre.lnk') -ErrorAction SilentlyContinue
$plan = '6b7c5a1e-0f52-4a0e-8b1d-4752414e5401'
if ((powercfg /getactivescheme) -match $plan) { powercfg /setactive SCHEME_BALANCED }
if ((powercfg /list) -match $plan) { powercfg /delete $plan }
"Removed. You can now delete $PSScriptRoot"
