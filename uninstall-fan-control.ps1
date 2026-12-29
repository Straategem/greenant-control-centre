# Removes the fan service. Stopping it gives the fans back to the laptop first.
param([switch]$Remove)
$ErrorActionPreference = 'Stop'; $name = 'GreenAntFan'
if (-not $Remove) {
  $p = Start-Process (Get-Process -Id $PID).Path -Verb RunAs -Wait -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$PSCommandPath`"", '-Remove'
  if ($p.ExitCode) { throw 'The fan service was not removed.' }
  'Fan control removed. Your laptop is running its own fans.'; return
}
if (Get-Service $name -ErrorAction SilentlyContinue) { Stop-Service $name -Force; (Get-Service $name).WaitForStatus('Stopped', '00:00:20'); & "$env:SystemRoot\System32\sc.exe" delete $name | Out-Null; Start-Sleep 1 }
Remove-Item (Join-Path $env:ProgramFiles 'GreenAnt\FanService') -Recurse -Force -ErrorAction SilentlyContinue
