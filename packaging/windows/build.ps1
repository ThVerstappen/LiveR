param(
    [string] $GStreamerRoot = $env:GSTREAMER_1_0_ROOT_MSVC_X86_64,
    [string] $CrtDir,
    [string] $MakeNsis = 'makensis.exe'
)
$ErrorActionPreference = 'Stop'
if (!$GStreamerRoot) { throw 'Specify -GStreamerRoot for the MSVC x86_64 runtime.' }
$GStreamerRoot = (Resolve-Path -LiteralPath $GStreamerRoot).Path
if (!$CrtDir) {
    $vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
    $vs = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    if (!$vs) { throw 'Specify -CrtDir for the x64 Microsoft.VC145.CRT redistributables.' }
    $CrtDir = "$vs\VC\Redist\MSVC\14.50.35710\x64\Microsoft.VC145.CRT"
}
$oldPkg = $env:PKG_CONFIG_PATH
$stage = $null
Push-Location "$PSScriptRoot\..\.."
try {
    $env:PKG_CONFIG_PATH = "$GStreamerRoot\lib\pkgconfig;$oldPkg"
    $meta = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw 'cargo metadata failed' }
    $version = ($meta.packages | Where-Object name -eq 'liver').version
    if ($version -notmatch '^\d+\.\d+\.\d+$') { throw 'Expected a numeric LiveR release version' }
    $exe = cargo build --locked --release --bin liver --message-format=json-render-diagnostics |
        ForEach-Object { ConvertFrom-Json -InputObject $_ } |
        Where-Object { $_.reason -eq 'compiler-artifact' -and $_.target.name -eq 'liver' -and $_.executable } |
        Select-Object -ExpandProperty executable
    if ($LASTEXITCODE -ne 0 -or @($exe).Count -ne 1 -or (Split-Path $exe -Leaf) -ne 'liver.exe') {
        throw 'cargo build did not produce the Windows liver.exe'
    }
    $pe = [System.Reflection.PortableExecutable.PEReader]::new([IO.File]::OpenRead($exe))
    try {
        if ($pe.PEHeaders.CoffHeader.Machine -ne 'Amd64') { throw 'Expected a Windows x64 executable' }
    } finally { $pe.Dispose() }
    $out = Join-Path $meta.target_directory 'windows'
    New-Item -ItemType Directory -Path $out -Force | Out-Null
    $stage = (New-Item -ItemType Directory -Path (Join-Path $out ([IO.Path]::GetRandomFileName()))).FullName
    $payload = Join-Path $stage 'payload'
    New-Item -ItemType Directory -Path "$payload\bin","$payload\lib\gstreamer-1.0" -Force | Out-Null
    Copy-Item -LiteralPath $exe -Destination "$payload\bin"
    Copy-Item -LiteralPath 'LICENSE','THIRD_PARTY_NOTICES.md' -Destination $payload
    foreach ($line in Get-Content -LiteralPath "$PSScriptRoot\runtime.sha256") {
        if ($line -notmatch '^([a-f0-9]{64})  (bin|crt|lib(?:exec)?/gstreamer-1\.0)/([\w.-]+\.(?:dll|exe))$') {
            throw "Invalid runtime manifest entry: $line"
        }
        $hash, $dir, $name = $Matches[1], $Matches[2], $Matches[3]
        $src = if ($dir -eq 'crt') { "$CrtDir\$name" } else { "$GStreamerRoot\$dir\$name" }
        $dest = if ($dir -eq 'lib/gstreamer-1.0') { "$payload\lib\gstreamer-1.0" } else { "$payload\bin" }
        Copy-Item -LiteralPath $src -Destination $dest
        if ((Get-FileHash -LiteralPath "$dest\$name").Hash -ne $hash) { throw "Unexpected runtime file: $src" }
    }
    # Generate exact deletion instructions from the same files NSIS will install.
    $files = Get-ChildItem -LiteralPath $payload -File -Recurse
    $delete = foreach ($file in $files) {
        'Delete "$INSTDIR\' + $file.FullName.Substring($payload.Length + 1) + '"'
    }
    Set-Content -LiteralPath "$stage\remove.nsh" -Value $delete -Encoding ascii
    $installer = "$out\LiveR-$version-x64-internal.exe"
    & $MakeNsis /V2 /WX /INPUTCHARSET UTF8 "/DSTAGE=$stage" "/DVERSION=$version" "/DOUTPUT=$installer" "$PSScriptRoot\liver.nsi"
    if ($LASTEXITCODE -ne 0) { throw 'NSIS failed' }
    Get-FileHash -LiteralPath $installer
} finally {
    Pop-Location
    $env:PKG_CONFIG_PATH = $oldPkg
    if ($stage -and (Test-Path -LiteralPath $stage) -and (Split-Path (Resolve-Path -LiteralPath $stage).Path) -eq $out) {
        Remove-Item -LiteralPath $stage -Recurse -Force
    }
}
