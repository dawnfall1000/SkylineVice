# Apply only to a staged coverage profile; the normal runner and profile stay stock.
param([Parameter(Mandatory)][string]$ProfilePath)
$ErrorActionPreference = 'Stop'
$profile = Get-Content -LiteralPath $ProfilePath -Raw
$av = [regex]'(?m)^sxe -c "(?<first>.*)" -c2 "(?<second>.*)" av(?=\r?$)'
$match = $av.Matches($profile)
if ($match.Count -ne 1) { throw 'Expected one staged first/second-chance AV filter' }
# Only look up dynamorio after CDB observes its load. Use PE SizeOfImage, not a
# preferred base, private symbol, or pseudo-register shared with title witnesses.
$range = '(@rip >= dynamorio) and (@rip < dynamorio+dwo(dynamorio+dwo(dynamorio+0x3c)+0x50))'
$first = '.if (' + $range + ') {gn} .else {' + $match[0].Groups['first'].Value + '}'
$filter = 'sxe -c "' + $first + '" -c2 "' + $match[0].Groups['second'].Value + '" av'
# The debugger runs from the stage directory. DR stays loaded for the debuggee lifetime.
Set-Content -LiteralPath (Join-Path (Split-Path -Parent $ProfilePath) 'svcov-av.cdb') `
    -Value @($filter, 'g') -Encoding ascii
$profile = $av.Replace($profile, { param($m)
    $m.Value + [Environment]::NewLine + 'sxe -c "$$><svcov-av.cdb" ld:dynamorio.dll'
})
Set-Content -LiteralPath $ProfilePath -Value $profile -Encoding ascii -NoNewline
