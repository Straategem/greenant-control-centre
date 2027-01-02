# For whoever publishes GreenAnt. Makes the signed list that tells GreenAnt about a new version.
# The private key is kept outside this folder, encrypted so only this Windows account on this computer can open it.
#   .\sign-update.ps1 -NewKey                      once, then put the public key it prints in rust\update\src\keys.rs
#   .\sign-update.ps1 -BackUpKey D:\key.backup     an encrypted copy, with a passphrase you choose
#   .\sign-update.ps1 -Version 0.4.2-beta -Out ..\greenant-website\public\updates\latest.json
param([switch]$NewKey, [string]$BackUpKey, [string]$Version, [string]$Out, [string]$KeyFolder = "$env:USERPROFILE\GreenAnt-signing")
$ErrorActionPreference = 'Stop'; $repo = 'Straategem/greenant-control-centre'; $file = "$KeyFolder\update-key.protected"
function Sign([string[]]$with, [string]$text) { Push-Location "$PSScriptRoot\rust"; try { $r = $text | cargo run -q --locked -p greenant-update --example sign -- @with; if ($LASTEXITCODE) { throw 'Signing failed.' }; $r } finally { Pop-Location } }
function Open-Key { $p = [Security.Cryptography.ProtectedData]::Unprotect([IO.File]::ReadAllBytes($file), $null, 'CurrentUser'); [Text.Encoding]::UTF8.GetString($p) }
Add-Type -AssemblyName System.Security.Cryptography.ProtectedData
if ($NewKey) {
  if (Test-Path $file) { throw "There's already a key at $file. Losing it would cut off everyone's updates, so it won't be replaced." }
  $private, $public = Sign 'new' ''; New-Item -ItemType Directory -Force $KeyFolder | Out-Null
  [IO.File]::WriteAllBytes($file, [Security.Cryptography.ProtectedData]::Protect([Text.Encoding]::UTF8.GetBytes($private), $null, 'CurrentUser')); if ((Open-Key) -ne $private) { throw "The key couldn't be read back." }
  icacls $KeyFolder /inheritance:r /grant:r "$([Security.Principal.WindowsIdentity]::GetCurrent().User.Value | ForEach-Object { "*$_" }):(OI)(CI)F" | Out-Null; "Public key: $public"
} elseif ($BackUpKey) {
  $one = Read-Host 'Passphrase (at least 16 characters)' -AsSecureString | ConvertFrom-SecureString -AsPlainText; if ($one.Length -lt 16) { throw 'Too short.' }; if ($one -cne (Read-Host 'Again' -AsSecureString | ConvertFrom-SecureString -AsPlainText)) { throw "They don't match." }
  $salt = [Security.Cryptography.RandomNumberGenerator]::GetBytes(16); $nonce = [Security.Cryptography.RandomNumberGenerator]::GetBytes(12); $k = [Security.Cryptography.Rfc2898DeriveBytes]::Pbkdf2($one, $salt, 1000000, 'SHA256', 32); $plain = [Text.Encoding]::UTF8.GetBytes((Open-Key)); $secret = [byte[]]::new($plain.Length); $tag = [byte[]]::new(16)
  $a = [Security.Cryptography.AesGcm]::new($k, 16); $a.Encrypt($nonce, $plain, $secret, $tag); $a.Dispose(); @{ about = 'GreenAnt update key. AES-256-GCM, key from PBKDF2-SHA256 with 1000000 rounds.'; salt = [Convert]::ToHexString($salt); nonce = [Convert]::ToHexString($nonce); tag = [Convert]::ToHexString($tag); data = [Convert]::ToHexString($secret) } | ConvertTo-Json | Set-Content $BackUpKey; "Saved. Keep it somewhere other than this computer, and the passphrase somewhere else again."
} elseif ($Version -and $Out) {
  # Reads the public release itself, and checks GitHub's record that these files were built there from this project's code.
  $notes = Get-Content "$PSScriptRoot\rust\update\releases.json" -Raw | ConvertFrom-Json; $n = $notes | Where-Object version -eq $Version; if (-not $n) { throw "Add $Version to rust\update\releases.json first." }
  if ((gh release view "v$Version" --repo $repo --json isDraft --jq .isDraft) -ne 'false') { throw "v$Version isn't published yet." }
  # The code on this computer decides which build is right, so nobody who takes over GitHub can choose another. Never fetch tags before this.
  $commit = git -C $PSScriptRoot rev-parse --verify "v$Version^{commit}"; if ($LASTEXITCODE) { throw "Tag v$Version on this computer first. Don't fetch it from GitHub." }
  if ((git -C $PSScriptRoot show "${commit}:rust/Cargo.toml") -notcontains "version = `"$Version`"") { throw "The code at v$Version says it's a different version." }; "Signing the build of commit $commit"
  $d = Join-Path ([IO.Path]::GetTempPath()) "greenant-sign-$([guid]::NewGuid().ToString('N'))"; New-Item -ItemType Directory $d | Out-Null
  try {
    gh release download "v$Version" --repo $repo --dir $d --pattern 'GreenAnt-*'; if ($LASTEXITCODE) { throw 'The release files could not be downloaded.' }; $files = [ordered]@{}
    foreach ($s in @{ windows = 'GreenAnt-windows.zip'; mac = 'GreenAnt-mac.zip'; linux = 'GreenAnt-linux.tar.gz' }.GetEnumerator()) {
      $f = "$d\$($s.Value)"; gh attestation verify $f --repo $repo --signer-workflow "$repo/.github/workflows/release.yml" --source-ref "refs/tags/v$Version" --source-digest $commit | Out-Null; if ($LASTEXITCODE) { throw "$($s.Value) has no valid build record." }
      $files[$s.Key] = [ordered]@{ name = $s.Value; size = (Get-Item $f).Length; sha256 = (Get-FileHash $f -Algorithm SHA256).Hash.ToLower() }
    }
    $list = [ordered]@{ version = $n.version; released = $n.released; kind = $n.kind; summary = $n.summary; notes = @($n.notes); files = $files; history = @($notes | Where-Object version -ne $Version | Select-Object -First 5 version, released, notes) }; if ($n.oldest_supported) { $list.oldest_supported = $n.oldest_supported }
    [IO.File]::WriteAllText("$d\list.json", ($list | ConvertTo-Json -Depth 6)); $signed = Sign 'list', "$d\list.json" (Open-Key); $to = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Out); New-Item -ItemType Directory -Force (Split-Path $to) | Out-Null; [IO.File]::WriteAllText($to, "$signed`n"); "Signed $Version, three files checked. Publish the website to send it out."
  } finally { Remove-Item -Recurse -Force $d }
} else { Get-Content $PSCommandPath -TotalCount 5 }
