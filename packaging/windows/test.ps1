# Run on a disposable Windows desktop with a D3D11 H.264 decoder.
param(
    [Parameter(Mandatory)][string] $Installer,
    [string] $UpgradeFrom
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
function Invoke-LiveRSetup([string] $File, [int] $Expected = 0, [string] $Options = '/S') {
    $process = Start-Process -FilePath $File -ArgumentList $Options -WindowStyle Hidden -Wait -PassThru
    if ($process.ExitCode -ne $Expected) { throw "$File exited with $($process.ExitCode)" }
    if ((Get-FileHash -LiteralPath $userSettings).Hash -ne $original) { throw 'User settings changed' }
}
function Assert-LiveRInstalled {
    $registration = Get-ItemProperty $key
    if ($registration.InstallLocation -ne $install -or
        (New-Object -ComObject WScript.Shell).CreateShortcut($link).TargetPath -ne $exe -or
        !(Test-Path $exe) -or !(Test-Path $remove)) { throw 'Incomplete registration' }
    $registration.DisplayVersion
}
function Wait-LiveRFrame([string] $Pattern) {
    $timeout = [Diagnostics.Stopwatch]::StartNew()
    do {
        $next = $app.StandardError.ReadLineAsync()
        if (!$next.Wait(10000) -or $null -eq $next.Result -or $timeout.Elapsed.TotalSeconds -gt 30) {
            throw "Missing frame matching $Pattern. Last sample: $line"
        }
        $line = $next.Result
    } until ($line -match $Pattern)
    $line
}
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class LiveRLayer {
    delegate bool EnumProc(IntPtr h, IntPtr p);
    [DllImport("user32.dll")] static extern IntPtr GetShellWindow();
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr parent, IntPtr after, string cls, string title);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint msg, IntPtr wp, IntPtr lp);
    public static bool Close(uint pid) {
        IntPtr worker = IntPtr.Zero, host = GetShellWindow();
        while (host != IntPtr.Zero) {
            IntPtr child = IntPtr.Zero;
            while ((child = FindWindowEx(host, child, "Static", null)) != IntPtr.Zero) {
                uint owner;
                GetWindowThreadProcessId(child, out owner);
                if (owner == pid) return PostMessageW(child, 0x10, IntPtr.Zero, IntPtr.Zero);
            }
            host = worker = FindWindowEx(IntPtr.Zero, worker, "WorkerW", null);
        }
        return false;
    }
    public static IntPtr Manager(uint pid) {
        IntPtr manager = IntPtr.Zero;
        EnumProc callback = (h, p) => {
            uint owner;
            GetWindowThreadProcessId(h, out owner);
            if (owner == pid && IsWindowVisible(h)) {
                var title = new System.Text.StringBuilder(64);
                GetWindowTextW(h, title, title.Capacity);
                if (title.ToString() == "LiveR") { manager = h; return false; }
            }
            return true;
        };
        EnumWindows(callback, IntPtr.Zero);
        return manager;
    }
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc callback, IntPtr lparam);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, System.Text.StringBuilder text, int max);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
}
'@
$userSettings = Join-Path ([Environment]::GetFolderPath('ApplicationData')) 'LiveR\settings.json'
$created = !(Test-Path -LiteralPath $userSettings)
if ($created) {
    New-Item -ItemType Directory -Path (Split-Path $userSettings) -Force | Out-Null
    New-Item -ItemType File -Path $userSettings -Value '{"version":1,"active":null,"library":[],"games":[]}' | Out-Null
}
$original = (Get-FileHash -LiteralPath $userSettings).Hash
$probe = Join-Path $install ([IO.Path]::GetRandomFileName())
if ($UpgradeFrom) {
    Invoke-LiveRSetup $UpgradeFrom
    $oldVersion = [version](Assert-LiveRInstalled)
    [IO.File]::WriteAllText($probe, 'retain')
}
Invoke-LiveRSetup $Installer
$version = [version](Assert-LiveRInstalled)
if ($UpgradeFrom) {
    if ($version -le $oldVersion) { throw 'Upgrade did not increase the installed version' }
    if ([IO.File]::ReadAllText($probe) -ne 'retain') { throw 'Upgrade changed an unrelated file' }
    "Upgraded $oldVersion to $version"
} else {
    [IO.File]::WriteAllText($probe, 'retain')
}
$display = (Get-ItemProperty $key).DisplayName
if ($display -cne 'LiveR (thử nghiệm nội bộ)') { throw 'Incorrect UTF-8 display name' }
if ((Get-FileHash "$install\LICENSE").Hash -ne (Get-FileHash "$PSScriptRoot\..\..\LICENSE").Hash) {
    throw 'Missing or incorrect LiveR license'
}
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
    Wait-LiveRFrame 'frames=[1-9]\d+ decoded=[1-9]\d+ loops=[1-9]\d* decoder=d3d11h264dec .*dxgi=[1-9]'
    $hwnd = [LiveRLayer]::Manager($app.Id)
    if ($hwnd -eq [IntPtr]::Zero -or ![LiveRLayer]::PostMessageW($hwnd, 0x10, [IntPtr]::Zero, [IntPtr]::Zero)) { throw 'Could not hide the manager' }
    $hide = [Diagnostics.Stopwatch]::StartNew()
    do {
        Start-Sleep -Milliseconds 50
        $app.Refresh()
        if ($app.HasExited -or $hide.Elapsed.TotalSeconds -gt 10) { throw 'Manager did not hide' }
    } while ([LiveRLayer]::Manager($app.Id) -ne [IntPtr]::Zero)
    if (![LiveRLayer]::Close($app.Id)) { throw 'Missing desktop layer' }
    Wait-LiveRFrame 'paused=1 .*lost=1 '
    Wait-LiveRFrame 'paused=0 .*lost=0 .*dxgi=[1-9]'
    $null = $app.StandardError.ReadToEndAsync()
    Invoke-LiveRSetup $Installer 2
    if ($app.HasExited) { throw 'Playback ended before the lifecycle check' }
} finally {
    if (!$app.HasExited) { $app.Kill() }
    $app.WaitForExit()
}
'Installed D3D11 loop, isolated plugins, hidden-manager reattachment, locked upgrade, abrupt stop OK'
$locked = [IO.File]::OpenRead("$install\bin\gstapp-1.0-0.dll")
try {
    # _?= runs the uninstaller in place so its actual return code is observable.
    Invoke-LiveRSetup $remove 2 "/S _?=$install"
    if (!(Test-Path $remove) -or !(Test-Path $key)) { throw 'Cannot retry a failed removal' }
} finally { $locked.Dispose() }
'Locked DLL retained registration and uninstaller OK'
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
if ($created -and (Get-FileHash -LiteralPath $userSettings).Hash -eq $original) {
    Remove-Item -LiteralPath $userSettings
}
'Reinstall and removal OK'
