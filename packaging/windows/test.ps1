# Run on a disposable Windows desktop with a D3D11 H.264 decoder.
param(
    [Parameter(Mandatory)][string] $Installer,
    [string] $UpgradeFrom = $Installer
)
$ErrorActionPreference = 'Stop'
$install = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'Programs\LiveR'
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\LiveR'
$link = Join-Path ([Environment]::GetFolderPath('Programs')) 'LiveR.lnk'
$exe = "$install\bin\liver.exe"
$remove = "$install\Uninstall.exe"
if ((Test-Path $key) -or (Test-Path $install) -or (Test-Path $link) -or (Get-Process liver -ErrorAction SilentlyContinue)) {
    throw 'LiveR already present. Use a clean test account.'
}
function Invoke-LiveRSetup([string] $File, [int] $Expected = 0) {
    $process = Start-Process -FilePath $File -ArgumentList '/S' -WindowStyle Hidden -Wait -PassThru
    if ($process.ExitCode -ne $Expected) { throw "$File exited with $($process.ExitCode)" }
}
function Assert-LiveRInstalled {
    $registration = Get-ItemProperty $key
    if ($registration.InstallLocation -ne $install -or
        (New-Object -ComObject WScript.Shell).CreateShortcut($link).TargetPath -ne $exe -or
        !(Test-Path $exe) -or !(Test-Path $remove)) { throw 'Incomplete registration' }
    $registration.DisplayVersion
}
Invoke-LiveRSetup $UpgradeFrom
Assert-LiveRInstalled
$probe = Join-Path $install ([IO.Path]::GetRandomFileName())
[IO.File]::WriteAllText($probe, 'retain')
Invoke-LiveRSetup $Installer
Assert-LiveRInstalled
if ((Get-ItemProperty $key).DisplayName -cne 'LiveR (thử nghiệm nội bộ)') { throw 'Incorrect UTF-8 display name' }
$sandbox = New-Item -ItemType Directory -Path (Join-Path $env:TEMP ([IO.Path]::GetRandomFileName()))
$profileDir = New-Item -ItemType Directory -Path "$sandbox\LiveR"
$video = @{Video = (Resolve-Path "$PSScriptRoot\..\..\tests\fixtures\short.mp4").Path}
$settings = "$profileDir\settings.json"
$json = @{version=1; active=$video; library=@($video); games=@()} | ConvertTo-Json -Depth 4
[IO.File]::WriteAllText($settings, $json)
$info = [Diagnostics.ProcessStartInfo]::new($exe)
$info.UseShellExecute = $false
$info.WorkingDirectory = $sandbox.FullName
$info.RedirectStandardError = $true
$info.EnvironmentVariables['APPDATA'] = $sandbox.FullName
$info.EnvironmentVariables['LOCALAPPDATA'] = $sandbox.FullName
$info.EnvironmentVariables['PATH'] = "$env:WINDIR\System32;$env:WINDIR"
$info.EnvironmentVariables['GST_PLUGIN_SYSTEM_PATH_1_0'] = "$sandbox\empty"
$info.EnvironmentVariables['GST_PLUGIN_SCANNER_1_0'] = "$sandbox\missing.exe"
$info.EnvironmentVariables['LIVER_TRACE_FRAMES'] = '1'
$app = [Diagnostics.Process]::Start($info)
try {
    $timeout = [Diagnostics.Stopwatch]::StartNew()
    do {
        $next = $app.StandardError.ReadLineAsync()
        if (!$next.Wait(10000) -or $null -eq $next.Result -or $timeout.Elapsed.TotalSeconds -gt 30) {
            throw "No looping D3D11 playback with DXGI feedback. Last sample: $line"
        }
        $line = $next.Result
    } until ($line -match 'frames=[1-9]\d+ decoded=[1-9]\d+ loops=[1-9]\d* decoder=d3d11h264dec .*dxgi=[1-9]')
    $line
    $drain = $app.StandardError.ReadToEndAsync()
    Invoke-LiveRSetup $Installer 2
    if ($app.HasExited) { throw 'Upgrade interrupted playback' }
} finally {
    if (!$app.HasExited) { $app.Kill() }
    $app.WaitForExit()
}
'Installed video loop, isolated plugins, locked upgrade, abrupt stop OK'
Invoke-LiveRSetup $remove
if ((Test-Path $key) -or (Test-Path $link) -or (Test-Path $exe) -or
    [IO.File]::ReadAllText($probe) -ne 'retain' -or [IO.File]::ReadAllText($settings) -ne $json) {
    throw 'Removal failed to preserve unrelated files or settings'
}
Remove-Item -LiteralPath $probe
Invoke-LiveRSetup $Installer
Assert-LiveRInstalled
Invoke-LiveRSetup $remove
if ((Test-Path $install) -or (Test-Path $key) -or (Test-Path $link)) { throw 'Removal incomplete' }
'Reinstall and removal OK'
