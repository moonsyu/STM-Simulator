# The app's window is a WebView2. Windows 11 has the runtime; a CI runner without it gets Microsoft's installer.
$ErrorActionPreference = 'Stop'
$client = '{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'
$keys = "HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\$client", "HKLM:\SOFTWARE\Microsoft\EdgeUpdate\Clients\$client", "HKCU:\Software\Microsoft\EdgeUpdate\Clients\$client"
function Get-Runtime { foreach ($key in $keys) { $version = (Get-ItemProperty $key -ErrorAction SilentlyContinue).pv; if ($version -and $version -ne '0.0.0.0') { return $version } } }
if (-not (Get-Runtime)) {
    $setup = Join-Path ([IO.Path]::GetTempPath()) 'MicrosoftEdgeWebview2Setup.exe'
    Invoke-WebRequest 'https://go.microsoft.com/fwlink/p/?LinkId=2124703' -OutFile $setup
    if ((Get-AuthenticodeSignature $setup).Status -ne 'Valid') { throw 'The WebView2 installer is not signed.' }
    Start-Process $setup -ArgumentList '/silent', '/install' -Wait
}
$version = Get-Runtime
if (-not $version) { throw 'The WebView2 runtime is missing.' }
"WebView2 runtime $version"
