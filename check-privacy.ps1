# Fails if the source contains network code or asks for admin rights.
$bad = 'System\.Net|HttpClient|WebClient|WebRequest|TcpClient|UdpClient|\bSockets?\b|WebView|winhttp|wininet|ws2_32|requireAdministrator|highestAvailable|runas'
$hits = Get-ChildItem "$PSScriptRoot\src" -Recurse -File -Include *.cs, *.xaml, *.csproj, *.manifest |
  Where-Object FullName -notmatch '\\(bin|obj)\\' | Select-String -Pattern $bad | Where-Object Line -notmatch 'Using Remove="System\.Net\.Http"'
if ($hits) { $hits | ForEach-Object { "$($_.Filename):$($_.LineNumber): $($_.Line.Trim())" }; Write-Error 'Found something to review.'; exit 1 }
'OK: no network code and no admin request found.'
