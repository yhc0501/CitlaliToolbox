param(
    [Parameter(Mandatory = $true)]
    [string]$Exe
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$exePath = (Resolve-Path $Exe).Path
$manifest = Join-Path $root 'assets\app.manifest'

$mt = Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\bin' -Directory |
    Sort-Object Name -Descending |
    ForEach-Object { Join-Path $_.FullName 'x64\mt.exe' } |
    Where-Object { Test-Path $_ } |
    Select-Object -First 1
if (-not $mt) {
    throw 'mt.exe not found. Please install the Windows SDK.'
}

& $mt -nologo -manifest $manifest "-outputresource:$exePath;#1"
if ($LASTEXITCODE -ne 0) {
    throw "Failed to update application manifest (mt.exe exit code $LASTEXITCODE)"
}
Write-Output "Patched manifest: $exePath"
