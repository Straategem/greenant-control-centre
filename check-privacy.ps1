# Fails if any part except the updater (rust/update) contains network code, if the updater could reach anywhere but its two fixed addresses, or if the app asks for admin rights.
$ErrorActionPreference = 'Stop'
$bad = 'System\.Net|HttpClient|WebClient|WebRequest|TcpClient|UdpClient|\bSockets?\b|WebView|winhttp|wininet|ws2_32|requireAdministrator|highestAvailable|runas|std::net|TcpStream|UdpSocket|TcpListener|reqwest|hyper\b|\bureq\b|\bcurl\b|\bpkexec\b|\bsudo\b'
$dirs = 'src', 'shared', 'fanservice', 'core', 'cli', 'rust' | ForEach-Object { "$PSScriptRoot\$_" } | Where-Object { Test-Path $_ }
$skip = [IO.Path]::Combine($PSScriptRoot, 'rust', 'update') + [IO.Path]::DirectorySeparatorChar # the last slash matters: without it, a folder called update2 would be skipped too
$hits = Get-ChildItem $dirs -Recurse -File -Include *.cs, *.xaml, *.csproj, *.manifest, *.rs, Cargo.toml |
  Where-Object { $_.FullName -notmatch '[\\/](bin|obj|target)[\\/]' -and -not $_.FullName.StartsWith($skip, [StringComparison]::Ordinal) } | Select-String -Pattern $bad | Where-Object Line -notmatch 'Using Remove="System\.Net\.Http"'
if ($hits) { $hits | ForEach-Object { "$($_.Filename):$($_.LineNumber): $($_.Line.Trim())" }; Write-Error 'Found something to review.'; exit 1 }
$updater = "$PSScriptRoot\rust\update"
if (Test-Path $updater) {
  # The updater may fetch, but only from these, only with GET, and it may never ask for admin rights.
  $code = Get-ChildItem "$updater\src" -Filter *.rs; $known = 'https://greenant.app/updates/latest.json', 'https://github.com/Straategem/greenant-control-centre/releases/download/', 'http://127.0.0.1:'
  $odd = $code | Select-String -Pattern 'https?://[^"\s]*' -AllMatches | ForEach-Object { $_.Matches.Value } | Where-Object { $u = $_; $u -ne 'https://' -and -not ($known | Where-Object { $u.StartsWith($_) }) }
  if ($odd) { "$($odd -join ', ')"; Write-Error 'The updater mentions an address that isn''t on the list.'; exit 1 }
  if (-not ($code | Select-String -SimpleMatch 'hosts: &["github.com", "release-assets.githubusercontent.com", "objects.githubusercontent.com"] }')) { Write-Error 'The list of download servers has changed.'; exit 1 }
  $no = $code | Select-String -Pattern '\.(post|put|patch|delete|send_json|send_form|send_empty|run)\(|requireAdministrator|runas|\bpkexec\b|\bsudo\b|TcpListener'; if ($no) { $no | ForEach-Object { "$($_.Filename):$($_.LineNumber)" }; Write-Error 'The updater could send something, listen, or ask for admin rights.'; exit 1 }
  if (Select-String -Path "$PSScriptRoot\.github\workflows\release.yml" -Pattern 'rehearsal' -Quiet) { Write-Error 'A release must never use the practice updater.'; exit 1 }
}
$lock = "$PSScriptRoot\rust\Cargo.lock"
if (Test-Path $lock) {
  # Only parts that end up in the desktop programs count. The lock file also lists web-only ones that are never built.
  # "webbrowser" is allowed only as GreenAnt's own empty stand-in, which is listed with a folder after its version.
  $net = '^((reqwest|hyper|hyper-util|ureq|curl|curl-sys|isahc|surf|attohttpc|minreq|tokio|socket2|rustls|native-tls|openssl|openssl-sys|quinn|tungstenite|self_update|sentry|async-net) |webbrowser v[^ ]+( \(\*\))?$)'
  foreach ($t in 'x86_64-pc-windows-msvc', 'x86_64-unknown-linux-gnu', 'aarch64-apple-darwin', 'x86_64-apple-darwin') {
    # Everything except the updater and the app that holds it.
    $parts = cargo tree --manifest-path "$PSScriptRoot/rust/Cargo.toml" --workspace --exclude greenant-update --prune greenant-update --locked --target $t -e normal,build --prefix none
    if ($LASTEXITCODE -or -not $parts) { Write-Error "The Rust parts for $t couldn't be listed."; exit 1 }
    $found = $parts | Where-Object { $_ -match $net } | Sort-Object -Unique
    if ($found) { "$($t): $($found -join ', ')"; Write-Error 'A Rust part can use the network.'; exit 1 }
  }
  if (Select-String $lock -Pattern '^source = "(?!registry\+https://github\.com/rust-lang/crates\.io-index)') { Write-Error 'A Rust part comes from somewhere other than crates.io.'; exit 1 }
}
'OK: only the updater can go online, only to its two addresses, and nothing asks for admin rights.'
