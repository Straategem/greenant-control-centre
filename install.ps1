# Builds GreenAnt and installs it for this user only. No admin rights needed.
$ErrorActionPreference = 'Stop'
$env:DOTNET_CLI_TELEMETRY_OPTOUT = '1'
$dest = Join-Path $env:USERPROFILE 'GreenAnt'
if (Get-Process GreenAnt -ErrorAction SilentlyContinue) { throw 'GreenAnt is running. Choose Exit from its tray icon, then try again.' }
dotnet build "$PSScriptRoot\src\GreenAnt.csproj" -c Release -v q -o "$PSScriptRoot\out"
if ($LASTEXITCODE) { throw 'The build failed.' }
New-Item -ItemType Directory -Force $dest | Out-Null
Get-ChildItem "$PSScriptRoot\out" -Exclude data | Copy-Item -Destination $dest -Recurse -Force
Copy-Item "$PSScriptRoot\uninstall.ps1" $dest -Force
Set-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' 'GreenAnt' "`"$dest\GreenAnt.exe`" --hidden"
$lnk = (New-Object -ComObject WScript.Shell).CreateShortcut((Join-Path ([Environment]::GetFolderPath('Programs')) 'GreenAnt Control Centre.lnk'))
$lnk.TargetPath = "$dest\GreenAnt.exe"; $lnk.WorkingDirectory = $dest; $lnk.Save()
Start-Process "$dest\GreenAnt.exe"
"Installed to $dest"
