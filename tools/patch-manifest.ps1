param(
    [Parameter(Mandatory = $true)]
    [string]$Exe
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
. (Join-Path $PSScriptRoot 'version.ps1')
$version = Get-CitlaliVersion -Root $root
$manifestVersion = "$version.0"
$exePath = (Resolve-Path $Exe).Path
$manifestTemplate = Join-Path $root 'assets\app.manifest'
$manifestText = [System.IO.File]::ReadAllText($manifestTemplate)
$manifestText = [regex]::Replace(
    $manifestText,
    '(assemblyIdentity\s+version=")[^"]+(")',
    "`${1}$manifestVersion`${2}"
)
if ($manifestText -notmatch "assemblyIdentity version=`"$([regex]::Escape($manifestVersion))`"") {
    throw "Failed to inject version $manifestVersion into $manifestTemplate"
}
$tempManifest = Join-Path ([System.IO.Path]::GetTempPath()) "CitlaliToolbox-$([Guid]::NewGuid().ToString('N')).manifest"

$mt = Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\bin' -Directory |
    Sort-Object Name -Descending |
    ForEach-Object { Join-Path $_.FullName 'x64\mt.exe' } |
    Where-Object { Test-Path $_ } |
    Select-Object -First 1
if (-not $mt) {
    throw 'mt.exe not found. Please install the Windows SDK.'
}

try {
    [System.IO.File]::WriteAllText($tempManifest, $manifestText, [System.Text.UTF8Encoding]::new($false))
    & $mt -nologo -manifest $tempManifest "-outputresource:$exePath;#1"
    if ($LASTEXITCODE -ne 0) {
        throw "Failed to update application manifest (mt.exe exit code $LASTEXITCODE)"
    }
} finally {
    Remove-Item -LiteralPath $tempManifest -Force -ErrorAction SilentlyContinue
}
Write-Output "Patched manifest: $exePath (version $manifestVersion)"
