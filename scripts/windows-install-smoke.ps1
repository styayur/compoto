# Run only on a disposable GitHub-hosted Windows runner, with synthetic data.
param([switch]$RequireSignedProduct)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or $env:RUNNER_OS -ne 'Windows') {
    throw 'This test needs a clean hosted Windows user profile.'
}
$old = Join-Path $env:APPDATA 'dev.styayur.developer-security-workspace'
$new = Join-Path $env:APPDATA 'dev.styayur.compoto'
$root = Join-Path $env:RUNNER_TEMP 'compoto-install-check'
foreach ($p in @($old, $new, $root)) {
    if (Test-Path -LiteralPath $p) { throw 'Profile or test directory already in use.' }
}
New-Item -ItemType Directory -Path $root | Out-Null
$legacy = Join-Path $root 'legacy'
$product = Join-Path $root 'product'
$previousInstaller = Join-Path $root 'previous.exe'
$installers = @(Get-ChildItem -Path 'src-tauri/target/release/bundle/nsis/Compoto_*_x64-setup.exe')
if ($installers.Count -ne 1) { throw 'Expected one Compoto x64 installer.' }
$cli = (Resolve-Path 'src-tauri/target/release/compoto-cli.exe').Path
$cert = 'docs/release/DSW-self-signed.cer'
Invoke-WebRequest -Uri 'https://github.com/styayur/compoto/releases/download/v1.0.1/Developer.Security.Workspace_1.0.1_x64-setup.exe' -OutFile $previousInstaller
if ((Get-FileHash -LiteralPath $previousInstaller).Hash -ne 'E003763E3E596747342CF0D917247CA8B8D301F93C603316B8041A81FE2F5FC9') {
    throw 'Unexpected historical installer.'
}
./scripts/verify-windows-signature.ps1 -Path $previousInstaller -CertificatePath $cert

function Invoke-InstallerCheck([string]$File, [string[]]$Options) {
    $p = Start-Process -FilePath $File -ArgumentList $Options -WindowStyle Hidden -Wait -PassThru
    if ($p.ExitCode -ne 0) { throw "Installer returned $($p.ExitCode)" }
}

function Test-NativeLaunch([string]$File, [string]$Database, [string]$Title) {
    $p = Start-Process -FilePath $File -WindowStyle Hidden -PassThru
    try {
        for ($i = 0; $i -lt 60; $i++) {
            Start-Sleep -Seconds 1
            $p.Refresh()
            if ($p.HasExited) { throw 'Desktop exited before verification.' }
            if ((Test-Path -LiteralPath $Database) -and $p.MainWindowTitle -eq $Title -and $p.Responding) {
                Write-Output "Native window ready for $Title"
                return
            }
        }
        throw 'No responsive desktop window with expected title and database.'
    } finally {
        if (-not $p.HasExited) {
            if (-not $p.CloseMainWindow() -or -not $p.WaitForExit(15000)) {
                Stop-Process -Id $p.Id
                throw 'Native window did not close normally.'
            }
        }
    }
}

$oldDb = Join-Path $old 'workspace.db'
$newDb = Join-Path $new 'workspace.db'
Invoke-InstallerCheck $previousInstaller @('/S', "/D=$legacy")
$oldExe = Join-Path $legacy 'developer-security-workspace.exe'
./scripts/verify-windows-signature.ps1 -Path $oldExe -CertificatePath $cert
Test-NativeLaunch $oldExe $oldDb 'Developer Security Workspace'
# Insert one synthetic registration into the real old schema.
@'
import pathlib, sqlite3, sys
db, directory = sys.argv[1:]
with sqlite3.connect(db) as c:
    assert c.execute("SELECT MAX(version) FROM schema_migrations").fetchone() == (2,)
    c.execute("INSERT INTO projects(id,name,path,last_opened_at,created_at) VALUES ('smoke','Synthetic',?,'2026-01-01','2026-01-01')", (chr(92)*2 + '?' + chr(92) + str(pathlib.Path(directory).resolve()),))
'@ | python - $oldDb $root
if ($LASTEXITCODE) { throw 'Legacy fixture failed.' }
$oldHash = (Get-FileHash -LiteralPath $oldDb).Hash
Invoke-InstallerCheck $installers[0].FullName @('/S', "/D=$product")
if (-not (Test-Path -LiteralPath $oldExe)) { throw 'Legacy app was displaced.' }
$installedCli = Join-Path $product 'compoto-cli.exe'
if (-not (Test-Path -LiteralPath $installedCli)) { throw 'Packaged CLI missing.' }
if ($RequireSignedProduct) {
    ./scripts/verify-windows-signature.ps1 -Path (Join-Path $product 'compoto.exe') -CertificatePath $cert
    ./scripts/verify-windows-signature.ps1 -Path $installedCli -CertificatePath $cert
}
Get-FileHash -Algorithm SHA256 -LiteralPath @($installers[0].FullName, $installedCli, $cli) | Format-List
& $installedCli migrate-dsw $oldDb $new --allow-write
if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath "$new/dsw-backup.db")) { throw 'Backup missing.' }
$exe = Join-Path $product 'compoto.exe'
Test-NativeLaunch $exe $newDb 'Compoto'
& $installedCli capabilities $newDb $root
if ($LASTEXITCODE) { throw 'Migrated workspace unavailable.' }
Invoke-InstallerCheck $installers[0].FullName @('/S', "/D=$product")
Test-NativeLaunch $exe $newDb 'Compoto'
& $cli capabilities $newDb $root
if ($LASTEXITCODE) { throw 'Reinstall lost workspace.' }
Invoke-InstallerCheck (Join-Path $product 'uninstall.exe') @('/S')
if ((Test-Path -LiteralPath $exe) -or -not (Test-Path -LiteralPath $oldExe)) { throw 'Unexpected uninstall state.' }
if ((Get-FileHash -LiteralPath $oldDb).Hash -ne $oldHash) { throw 'Legacy database changed.' }
if (-not (Test-Path -LiteralPath "$new/dsw-backup.db")) { throw 'Uninstall removed backup.' }
if (Test-Path -LiteralPath $installedCli) { throw 'Uninstall retained packaged CLI.' }
& $cli capabilities $newDb $root
if ($LASTEXITCODE) { throw 'Uninstall lost migrated workspace.' }
$restored = Join-Path $root 'restored'
& $cli migrate-dsw (Join-Path $new 'dsw-backup.db') $restored --allow-write
if ($LASTEXITCODE) { throw 'Retained snapshot did not restore.' }
& $cli capabilities (Join-Path $restored 'workspace.db') $root
if ($LASTEXITCODE) { throw 'Restored workspace unavailable.' }
Write-Output 'Verified packaged and standalone CLI and restore after uninstall.'
Invoke-InstallerCheck (Join-Path $legacy 'uninstall.exe') @('/S')
if (Test-Path -LiteralPath $oldExe) { throw 'Legacy app still installed.' }
Write-Output 'Verified DSW co-install, explicit migration, native windows, same-version reinstall and uninstall.'
