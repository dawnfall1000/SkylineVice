# Local title data: SKYLINEVICE_DUMP (or -Dump/-Pkg) names an extracted dump folder or a PS5 game
# package (*.pkg, read in place through sv-pkgfs / tools/pkgfs/pkgfs.py; nothing is extracted).
function Test-SkylineViceDumpPackage([string]$Root) {
    (Test-Path -LiteralPath $Root -PathType Leaf) -or ([IO.Path]::GetExtension($Root) -ieq '.pkg')
}

function Get-SkylineViceDumpRoot([string]$Override) {
    $root = if ($Override) { $Override } else { $env:SKYLINEVICE_DUMP }
    if (-not $root) { throw 'Set SKYLINEVICE_DUMP to the extracted PS5 dump root or the game .pkg (or pass -Dump/-Pkg).' }
    if (-not (Test-Path -LiteralPath $root)) { throw "SKYLINEVICE_DUMP does not exist: $root" }
    if (-not (Test-SkylineViceDumpPackage $root) -and -not (Test-Path -LiteralPath $root -PathType Container)) {
        throw "SKYLINEVICE_DUMP is neither a dump directory nor a .pkg: $root"
    }
    (Resolve-Path -LiteralPath $root).Path
}

function Invoke-SkylineViceDumpTool([string]$Root, [string[]]$Arguments) {
    $tool = Join-Path $PSScriptRoot 'dump_path.py'
    $output = & py -3 -I $tool --dump $Root @Arguments
    if ($LASTEXITCODE) { return $null }
    $output
}

# @{ Size; IsDir } of a dump member, or $null when it does not exist.
function Get-SkylineViceDumpItem([string]$Root, [string]$Relative) {
    if (-not (Test-SkylineViceDumpPackage $Root)) {
        $item = Get-Item -LiteralPath (Join-Path $Root $Relative) -Force -ErrorAction SilentlyContinue
        if (-not $item) { return $null }
        return @{ Size = if ($item.PSIsContainer) { 0 } else { $item.Length }; IsDir = [bool]$item.PSIsContainer }
    }
    $line = Invoke-SkylineViceDumpTool $Root @('stat', $Relative)
    if (-not $line) { return $null }
    $size, $kind = "$line".Trim() -split '\s+'
    @{ Size = [uint64]$size; IsDir = $kind -eq 'dir' }
}

# Bytes [Offset, Offset+Length) of a dump member (positional; no full-file load).
function Read-SkylineViceDumpBytes([string]$Root, [string]$Relative, [uint64]$Offset = 0, [int]$Length = 16) {
    if (-not (Test-SkylineViceDumpPackage $Root)) {
        $stream = [IO.File]::OpenRead((Join-Path $Root $Relative))
        try {
            $null = $stream.Seek([int64]$Offset, 'Begin')
            $buffer = [byte[]]::new($Length)
            $read = $stream.Read($buffer, 0, $Length)
            return $buffer[0..($read - 1)]
        } finally { $stream.Dispose() }
    }
    $temp = [IO.Path]::GetTempFileName()
    try {
        $null = Invoke-SkylineViceDumpTool $Root @('cat', $Relative, '--offset', "$Offset", '--length', "$Length", '--out', $temp)
        [IO.File]::ReadAllBytes($temp)
    } finally { Remove-Item -LiteralPath $temp -Force -ErrorAction SilentlyContinue }
}
