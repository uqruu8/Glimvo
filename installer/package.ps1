$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
    throw 'This installation test requires a disposable GitHub-hosted Windows runner.'
}

function Invoke-SetupProcess([string]$Path, [string]$Options) {
    $process = Start-Process -FilePath $Path -ArgumentList $Options -WindowStyle Hidden -Wait -PassThru
    if ($process.ExitCode -ne 0) { throw "$Path exited with $($process.ExitCode)" }
}

$compiler = Join-Path $env:RUNNER_TEMP 'inno-7.1.1'
$bootstrap = Join-Path $env:RUNNER_TEMP 'innosetup-7.1.1-x64.exe'
$url = 'https://github.com/jrsoftware/issrc/releases/download/is-7_1_1/innosetup-7.1.1-x64.exe'
Invoke-WebRequest $url -OutFile $bootstrap
if ((Get-FileHash $bootstrap).Hash -ne '8a5a6711c3766a6e5fb74f280ba0e3551e719ce94538d901fdbd1f8f9920b3f0') {
    throw 'Inno Setup compiler checksum mismatch'
}
$silent = '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP-'
Invoke-SetupProcess $bootstrap "$silent /CURRENTUSER /NOICONS /DIR=""$compiler"""
& "$compiler\ISCC.exe" "$PSScriptRoot\glimvo.iss"
if ($LASTEXITCODE) { throw 'Installer compilation failed' }

$source = Get-Item 'target\release\glimvo.exe'
$version = $source.VersionInfo.ProductVersion
$setup = Get-Item "dist\release\Glimvo-$version-setup-x64.exe"
Copy-Item -LiteralPath $source.FullName -Destination "dist\release\Glimvo-$version-portable-x64.exe"
$app = Join-Path $env:LOCALAPPDATA 'Programs\Glimvo\Glimvo.exe'
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Glimvo_is1'
$links = 'Programs','Desktop','Startup' | ForEach-Object {
    Join-Path ([Environment]::GetFolderPath($_)) 'Glimvo.lnk'
}
$shell = New-Object -ComObject WScript.Shell
foreach ($lang in 'en','ar') {
    $tasks = if ($lang -eq 'ar') { '/TASKS=desktopicon,startup' } else { '' }
    Invoke-SetupProcess $setup.FullName "$silent /LANG=$lang $tasks"
    $entry = Get-ItemProperty -LiteralPath $key
    if ($entry.DisplayName -ne 'Glimvo' -or $entry.Publisher -ne 'uqruu8' -or $entry.DisplayVersion -ne $version) {
        throw 'Unexpected uninstall metadata'
    }
    if ((Get-FileHash $app).Hash -ne (Get-FileHash $source).Hash) { throw 'Installed EXE mismatch' }
    foreach ($link in $links) {
        $expected = $link -eq $links[0] -or $lang -eq 'ar'
        if ((Test-Path -LiteralPath $link) -ne $expected) { throw "Unexpected shortcut state for $link" }
        if ($expected -and $shell.CreateShortcut($link).TargetPath -ne $app) { throw "Wrong shortcut target for $link" }
    }
    if ($lang -eq 'en') {
        $running = Start-Process -FilePath $app -WindowStyle Hidden -PassThru
        if (!$running.WaitForInputIdle(15000) -or $running.HasExited) { throw 'Glimvo did not start' }
        Invoke-SetupProcess $setup.FullName "$silent /LANG=$lang /CLOSEAPPLICATIONS /NORESTARTAPPLICATIONS"
        if (!$running.WaitForExit(10000)) { throw 'Setup did not close the running app' }
        if ((Get-FileHash $app).Hash -ne (Get-FileHash $source).Hash) { throw 'Upgrade EXE mismatch' }
        Write-Host 'Verified upgrade while Glimvo was running'
    }
    Invoke-SetupProcess ($entry.UninstallString.Trim('"')) $silent
    if ((Test-Path -LiteralPath $app) -or (Test-Path -LiteralPath $key)) { throw 'Uninstall failed' }
    foreach ($link in $links) {
        if (Test-Path -LiteralPath $link) { throw "Shortcut left after uninstall: $link" }
    }
    Write-Host "Verified $lang install, shortcuts and uninstall"
}
