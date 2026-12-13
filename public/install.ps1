# Oper installer for Windows.
#
#   irm https://raw.githubusercontent.com/CHELVYN01/oper/website/public/install.ps1 | iex
#
# Downloads the installer of the latest Oper release from GitHub, checks it against
# the release's SHA256SUMS.txt and runs it.
& {
  $ErrorActionPreference = 'Stop'
  $ProgressPreference = 'SilentlyContinue'
  [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

  $repo = 'CHELVYN01/oper'
  $release = Invoke-RestMethod "https://api.github.com/repos/$repo/releases/latest" `
    -Headers @{ 'User-Agent' = 'oper-installer' }
  $exe = $release.assets | Where-Object { $_.name -like '*_x64-setup.exe' } | Select-Object -First 1
  $sums = $release.assets | Where-Object { $_.name -eq 'SHA256SUMS.txt' } | Select-Object -First 1
  if (-not $exe -or -not $sums) { throw "The latest release has no Windows installer." }

  $out = Join-Path $env:TEMP $exe.name
  $sumFile = Join-Path $env:TEMP 'Oper-SHA256SUMS.txt'
  Write-Host "==> Downloading $($exe.name) ($($release.tag_name))"
  Invoke-WebRequest $exe.browser_download_url -OutFile $out -UseBasicParsing
  Invoke-WebRequest $sums.browser_download_url -OutFile $sumFile -UseBasicParsing

  $line = Get-Content $sumFile | Where-Object { ($_ -split '\s+')[1] -eq $exe.name } | Select-Object -First 1
  $expected = ($line -split '\s+')[0]
  $actual = (Get-FileHash $out -Algorithm SHA256).Hash
  if (-not $expected -or $expected -ne $actual) {
    Remove-Item $out, $sumFile -ErrorAction SilentlyContinue
    throw "Checksum mismatch for $($exe.name)."
  }
  Write-Host '==> Checksum OK'

  Write-Host '==> Running the installer'
  Start-Process -FilePath $out -Wait
  Remove-Item $out, $sumFile -ErrorAction SilentlyContinue
  Write-Host "==> Done. Open Oper from the Start menu."
}
