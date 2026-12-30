# Optional: adds custom fan control. Builds the fan service, then asks for admin approval once to install it.
# It only works on laptops listed in shared\TestedModels.cs, and does nothing on others.
# -ShowCommand prints what would run with admin rights, and installs nothing.
param([switch]$ShowCommand)
$ErrorActionPreference = 'Stop'; $built = "$PSScriptRoot\out-service"
if (Test-Path $built) { Remove-Item $built -Recurse -Force } # this script's own output, so nothing old is ever installed
$env:DOTNET_CLI_TELEMETRY_OPTOUT = '1'
dotnet build "$PSScriptRoot\fanservice\GreenAnt.FanService.csproj" -c Release -v q --no-incremental -o $built | Out-Host
if ($LASTEXITCODE) { throw 'The build failed.' }
# The admin step is passed as fixed text holding each file's fingerprint, not as a script file another program could change while you decide.
# It copies the files to a folder only admins can write to, checks them there, and only then installs them.
$files = (Get-ChildItem $built -Recurse -File | ForEach-Object {
  $n = $_.FullName.Substring($built.Length + 1); if ($n -notmatch '^[\w.\-\\]+$') { throw "Unexpected file: $n" }
  "'$n'='$((Get-FileHash $_.FullName -Algorithm SHA256).Hash)'" }) -join ';'
$admin = @'
$ErrorActionPreference='Stop'; $env:PSModulePath="$PSHOME\Modules"; $name='GreenAntFan'; $from='#FROM#'; $files=@{#FILES#}
try {
  $home1=[Environment]::GetFolderPath('ProgramFiles')+'\GreenAnt'; $dest="$home1\FanService"; $new="$home1\FanService.new"
  if (Test-Path -LiteralPath $new) { Remove-Item -LiteralPath $new -Recurse -Force }
  foreach ($f in $files.Keys) { [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName("$new\$f")); [IO.File]::Copy("$from\$f","$new\$f") }
  foreach ($f in $files.Keys) { if ((Get-FileHash -LiteralPath "$new\$f" -Algorithm SHA256).Hash -ne $files[$f]) { Remove-Item -LiteralPath $new -Recurse -Force; exit 2 } }
  if (Get-Service $name -ErrorAction SilentlyContinue) { Stop-Service $name -Force; (Get-Service $name).WaitForStatus('Stopped','00:01:30'); Start-Sleep 1 }
  [void][IO.Directory]::CreateDirectory($dest); Get-ChildItem -LiteralPath $dest -Force | Where-Object Name -ne 'state' | Remove-Item -Recurse -Force
  Get-ChildItem -LiteralPath $new -Force | Move-Item -Destination $dest; Remove-Item -LiteralPath $new -Recurse -Force
  if (-not (Get-Service $name -ErrorAction SilentlyContinue)) { [void](New-Service $name -BinaryPathName "`"$dest\GreenAnt.FanService.exe`"" -DisplayName 'GreenAnt Fan Control' -StartupType Automatic -Description 'Runs your GreenAnt fan curve and gives the fans back to the laptop when stopped.') }
  [void](& "$([Environment]::SystemDirectory)\sc.exe" failure $name reset= 86400 actions= restart/5000/restart/5000/restart/5000)
  Start-Service $name; exit 0
} catch { exit 1 }
'@.Replace('#FROM#', $built.Replace("'", "''")).Replace('#FILES#', $files)
if ($ShowCommand) { return $admin }
$ps = "$([Environment]::SystemDirectory)\WindowsPowerShell\v1.0\powershell.exe"
$p = Start-Process $ps -Verb RunAs -Wait -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-NonInteractive', '-EncodedCommand', ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($admin)))
if ($p.ExitCode -eq 2) { throw "The files changed between building and installing, so nothing was installed. If you didn't change them, check this PC for malware." }
if ($p.ExitCode) { throw 'The fan service was not installed.' }
"Fan control installed. Open GreenAnt's Fans tab."
