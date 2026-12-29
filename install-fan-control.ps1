# Optional: adds custom fan control. Builds the fan service, then asks for admin approval once to install it.
# It only works on laptops listed as tested in fanservice\FanController.cs, and does nothing on others.
param([switch]$Install)
$ErrorActionPreference = 'Stop'; $name = 'GreenAntFan'; $built = "$PSScriptRoot\out-service"
$dest = Join-Path $env:ProgramFiles 'GreenAnt\FanService' # only admins can change files here, so the service can't be tampered with
if (-not $Install) {
  $env:DOTNET_CLI_TELEMETRY_OPTOUT = '1'
  dotnet build "$PSScriptRoot\fanservice\GreenAnt.FanService.csproj" -c Release -v q -o $built
  if ($LASTEXITCODE) { throw 'The build failed.' }
  $p = Start-Process (Get-Process -Id $PID).Path -Verb RunAs -Wait -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$PSCommandPath`"", '-Install'
  if ($p.ExitCode) { throw 'The fan service was not installed.' }
  "Fan control installed. Open GreenAnt's Fans tab."; return
}
if (Get-Service $name -ErrorAction SilentlyContinue) { Stop-Service $name -Force; (Get-Service $name).WaitForStatus('Stopped', '00:00:20'); Start-Sleep 1 }
New-Item -ItemType Directory -Force $dest | Out-Null
Copy-Item "$built\*" $dest -Recurse -Force
if (-not (Get-Service $name -ErrorAction SilentlyContinue)) {
  New-Service $name -BinaryPathName "`"$dest\GreenAnt.FanService.exe`"" -DisplayName 'GreenAnt Fan Control' -StartupType Automatic -Description 'Runs your GreenAnt fan curve and gives the fans back to the laptop when stopped.' | Out-Null
}
& "$env:SystemRoot\System32\sc.exe" failure $name reset= 86400 actions= restart/5000/restart/5000/restart/5000 | Out-Null
Start-Service $name
