function Get-SkylineViceDumpRoot([string]$Override) {
    $root = if ($Override) { $Override } else { $env:SKYLINEVICE_DUMP }
    if (-not $root) { throw 'Set SKYLINEVICE_DUMP to the extracted PS5 dump root (or pass -Dump).' }
    if (-not (Test-Path -LiteralPath $root -PathType Container)) {
        throw "SKYLINEVICE_DUMP is not a directory: $root"
    }
    (Resolve-Path -LiteralPath $root).Path
}
