# Fails if the source or the Rust parts it's built from contain network code, or if the app asks for admin rights.
$ErrorActionPreference = 'Stop'
$bad = 'System\.Net|HttpClient|WebClient|WebRequest|TcpClient|UdpClient|\bSockets?\b|WebView|winhttp|wininet|ws2_32|requireAdministrator|highestAvailable|runas|std::net|TcpStream|UdpSocket|TcpListener|reqwest|hyper\b|\bureq\b|\bcurl\b|\bpkexec\b|\bsudo\b'
$dirs = 'src', 'shared', 'fanservice', 'core', 'cli', 'rust' | ForEach-Object { "$PSScriptRoot\$_" } | Where-Object { Test-Path $_ }
$hits = Get-ChildItem $dirs -Recurse -File -Include *.cs, *.xaml, *.csproj, *.manifest, *.rs, Cargo.toml |
  Where-Object FullName -notmatch '[\\/](bin|obj|target)[\\/]' | Select-String -Pattern $bad | Where-Object Line -notmatch 'Using Remove="System\.Net\.Http"'
if ($hits) { $hits | ForEach-Object { "$($_.Filename):$($_.LineNumber): $($_.Line.Trim())" }; Write-Error 'Found something to review.'; exit 1 }
$lock = "$PSScriptRoot\rust\Cargo.lock"
if (Test-Path $lock) {
  # Only parts that end up in the desktop programs count. The lock file also lists web-only ones that are never built.
  # "webbrowser" is allowed only as GreenAnt's own empty stand-in, which is listed with a folder after its version.
  $net = '^((reqwest|hyper|hyper-util|ureq|curl|curl-sys|isahc|surf|attohttpc|minreq|tokio|socket2|rustls|native-tls|openssl|openssl-sys|quinn|tungstenite|self_update|sentry|async-net) |webbrowser v[^ ]+( \(\*\))?$)'
  foreach ($t in 'x86_64-pc-windows-msvc', 'x86_64-unknown-linux-gnu', 'aarch64-apple-darwin', 'x86_64-apple-darwin') {
    $parts = cargo tree --manifest-path "$PSScriptRoot/rust/Cargo.toml" --workspace --locked --target $t -e normal,build --prefix none
    if ($LASTEXITCODE -or -not $parts) { Write-Error "The Rust parts for $t couldn't be listed."; exit 1 }
    $found = $parts | Where-Object { $_ -match $net } | Sort-Object -Unique
    if ($found) { "$($t): $($found -join ', ')"; Write-Error 'A Rust part can use the network.'; exit 1 }
  }
  if (Select-String $lock -Pattern '^source = "(?!registry\+https://github\.com/rust-lang/crates\.io-index)') { Write-Error 'A Rust part comes from somewhere other than crates.io.'; exit 1 }
}
'OK: no network code and no admin request found.'
