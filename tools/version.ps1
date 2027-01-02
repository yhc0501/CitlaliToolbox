function Get-CitlaliVersion {
    param(
        [Parameter(Mandatory = $true)]
        [string]$Root
    )

    $cargoToml = Join-Path $Root 'Cargo.toml'
    if (-not (Test-Path $cargoToml)) {
        throw "Cargo.toml not found: $cargoToml"
    }
    $match = Select-String -Path $cargoToml -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
    if (-not $match) {
        throw "Unable to read package.version from $cargoToml"
    }
    return $match.Matches[0].Groups[1].Value
}
