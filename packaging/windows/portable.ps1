# Package the tested x64 program with external GStreamer and Microsoft runtimes.
param(
    [Parameter(Mandatory)][string] $Executable,
    [Parameter(Mandatory)][ValidatePattern('^[0-9a-fA-F]{64}$')][string] $Sha256
)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path "$PSScriptRoot\..\..").Path
$exe = (Resolve-Path -LiteralPath $Executable).Path
$meta = cargo metadata --no-deps --locked --offline --format-version 1 --manifest-path "$root\Cargo.toml" | ConvertFrom-Json
if ($LASTEXITCODE) { throw 'Cannot read Cargo metadata' }
$version = ($meta.packages | Where-Object name -eq 'liver').version
if ($version -notmatch '^\d+\.\d+\.\d+$') { throw 'Expected a numeric release version' }
$pe = [System.Reflection.PortableExecutable.PEReader]::new([IO.File]::OpenRead($exe))
try {
    if ($pe.PEHeaders.CoffHeader.Machine -ne 'Amd64') { throw 'Expected Windows x64' }
} finally { $pe.Dispose() }
$manifest = Get-Content "$PSScriptRoot\runtime.sha256"
$launcher = Get-Content "$PSScriptRoot\LiveR.cmd"
$dlls = $manifest | ForEach-Object { if ($_ -match '  bin/([\w.-]+\.dll)$') { $Matches[1] } }
$plugins = $manifest | ForEach-Object { if ($_ -match '  lib/gstreamer-1\.0/([\w.-]+\.dll)$') { $Matches[1] } }
if (!$launcher.Contains('set "DLLS=' + ($dlls -join ' ') + ' openh264-7.dll"') -or
    !$launcher.Contains('set "PLUGINS=' + ($plugins -join ' ') + ' gstopenh264.dll"')) {
    throw 'LiveR.cmd must use the tested GStreamer files and OpenH264 fallback'
}
$files = @{
    'bin/liver.exe' = $exe
    'LiveR.cmd' = "$PSScriptRoot\LiveR.cmd"
    'README.txt' = "$PSScriptRoot\README.txt"
    'LICENSE' = "$root\LICENSE"
    'THIRD_PARTY_NOTICES.md' = "$root\THIRD_PARTY_NOTICES.md"
}
$out = Join-Path $meta.target_directory 'prerelease'
New-Item -ItemType Directory -Force -Path $out | Out-Null
$zip = "$out\LiveR-$version-windows-x64.zip"
$tmp = "$zip.$([IO.Path]::GetRandomFileName())"
$archive = [IO.Compression.ZipFile]::Open($tmp, 'Create')
try {
    try {
        foreach ($name in $files.Keys | Sort-Object) {
            $null = [IO.Compression.ZipFileExtensions]::CreateEntryFromFile(
                $archive, $files[$name], "LiveR-$version/$name")
        }
    } finally { $archive.Dispose() }
    $archive = [IO.Compression.ZipFile]::OpenRead($tmp)
    try {
        if ($archive.Entries.Count -ne $files.Count) { throw 'Unexpected payload' }
        foreach ($entry in $archive.Entries) {
            $name = $entry.FullName.Substring("LiveR-$version/".Length)
            $stream = $entry.Open()
            try { $actual = (Get-FileHash -InputStream $stream).Hash }
            finally { $stream.Dispose() }
            $expected = if ($name -eq 'bin/liver.exe') { $Sha256 } else { (Get-FileHash -LiteralPath $files[$name]).Hash }
            if ($actual -ne $expected) { throw "Unexpected SHA-256 for $($entry.Name)" }
        }
    } finally { $archive.Dispose() }
    [IO.File]::Move($tmp, $zip, $true)
    Get-FileHash -LiteralPath $zip
} finally {
    if (Test-Path -LiteralPath $tmp) { Remove-Item -LiteralPath $tmp }
}
