# Removes the fan service. Stopping it gives the fans back to the laptop first. The admin step is fixed text, not a script file that could be changed.
param([switch]$ShowCommand)
$ErrorActionPreference = 'Stop'
$admin = @'
$ErrorActionPreference='Stop'; $env:PSModulePath="$PSHOME\Modules"; $name='GreenAntFan'
try {
  $dest=[Environment]::GetFolderPath('ProgramFiles')+'\GreenAnt\FanService'; $state="$dest\state\fan.json"
  if (Get-Service $name -ErrorAction SilentlyContinue) {
    Stop-Service $name -Force; (Get-Service $name).WaitForStatus('Stopped','00:01:30'); Start-Sleep 1
    if ((Test-Path -LiteralPath $state) -and (Get-Content -LiteralPath $state -Raw | ConvertFrom-Json).Ours) { Start-Service $name; exit 3 } # the laptop's own curve isn't back yet, and this folder holds the only copy
    [void](& "$([Environment]::SystemDirectory)\sc.exe" delete $name); Start-Sleep 1
  }
  if (Test-Path -LiteralPath $dest) { Remove-Item -LiteralPath $dest -Recurse -Force }; exit 0
} catch { exit 1 }
'@
if ($ShowCommand) { return $admin }
$ps = "$([Environment]::SystemDirectory)\WindowsPowerShell\v1.0\powershell.exe"
$p = Start-Process $ps -Verb RunAs -Wait -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-NonInteractive', '-EncodedCommand', ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($admin)))
if ($p.ExitCode -eq 3) { throw "The laptop's own fan curve couldn't be put back yet, so nothing was removed. Restart the laptop and try again." }
if ($p.ExitCode) { throw 'The fan service was not removed.' }
'Fan control removed. Your laptop is running its own fans.'
