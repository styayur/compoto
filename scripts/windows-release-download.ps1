# Only download the expected Compoto release. Never run a file supplied by a URL in release metadata.
param([Parameter(Mandatory)][string]$Commit)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or $env:RUNNER_OS -ne 'Windows') {
    throw 'Published installer verification requires a clean hosted Windows runner.'
}
if ($Commit -cnotmatch '^[a-f0-9]{40}$') { throw 'Expected a full commit SHA.' }
$version = (Get-Content -LiteralPath package.json -Raw | ConvertFrom-Json).version
if ($version -cnotmatch '^0\.[0-9]+\.[0-9]+$') { throw 'Unexpected Compoto product version.' }
$tag = "v$version"
$base = 'repos/styayur/compoto'
$release = gh api "$base/releases/latest" | ConvertFrom-Json
if ($LASTEXITCODE -or $release.draft -or $release.prerelease -or $release.tag_name -cne $tag) {
    throw 'Unexpected Latest release.'
}
$target = gh api "$base/commits/refs/tags/$tag" --jq '.sha'
if ($LASTEXITCODE -or $target -cne $Commit) { throw 'Tag commit mismatch.' }

$installer = "Compoto_$($version)_x64-setup.exe"
$expected = @($installer, 'compoto-cli.exe', 'DSW-self-signed.cer', 'THIRD_PARTY_NOTICES.txt', 'LICENSE', 'SHA256SUMS.txt')
if ($release.assets.Count -ne $expected.Count) { throw 'Unexpected asset count.' }
$bundle = 'src-tauri/target/release/bundle/nsis'
if (Test-Path -LiteralPath 'src-tauri/target/release') { throw 'Expected a clean checkout.' }
New-Item -ItemType Directory -Path $bundle | Out-Null
$digests = @{}
foreach ($name in $expected) {
    $item = @($release.assets | Where-Object { $_.name -ceq $name })
    if ($item.Count -ne 1) { throw "Unexpected asset set for $name" }
    $file = if ($name -ceq $installer) { Join-Path $bundle $name } else { Join-Path 'src-tauri/target/release' $name }
    Invoke-WebRequest -Uri "https://github.com/styayur/compoto/releases/download/$tag/$name" -OutFile $file
    $hash = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash
    if ($item[0].digest -ne "sha256:$hash" -or $item[0].size -ne (Get-Item -LiteralPath $file).Length) {
        throw "Published digest or length mismatch for $name"
    }
    $digests[$name] = $hash
    Write-Output "$hash  $name"
}
$cert = 'docs/release/DSW-self-signed.cer'
if ($digests['DSW-self-signed.cer'] -ne (Get-FileHash -LiteralPath $cert).Hash) { throw 'Publisher certificate changed.' }
foreach ($name in @('THIRD_PARTY_NOTICES.txt', 'LICENSE')) {
    if ($digests[$name] -ne (Get-FileHash -LiteralPath $name).Hash) { throw "Published text changed for $name" }
}
$lines = @(Get-Content -LiteralPath 'src-tauri/target/release/SHA256SUMS.txt')
if ($lines.Count -ne 5) { throw 'Unexpected checksum manifest length.' }
foreach ($name in $expected[0..4]) {
    if ($lines -notcontains "$($digests[$name])  $name") { throw "Manifest mismatch for $name" }
}
./scripts/verify-windows-signature.ps1 -Path (Join-Path $bundle $installer) -CertificatePath $cert
./scripts/verify-windows-signature.ps1 -Path 'src-tauri/target/release/compoto-cli.exe' -CertificatePath $cert
Remove-Item -LiteralPath Env:GH_TOKEN -ErrorAction SilentlyContinue
Write-Output "Verified published Latest $tag at $Commit and all six downloads."
./scripts/windows-install-smoke.ps1 -RequireSignedProduct
