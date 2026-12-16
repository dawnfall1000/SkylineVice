# Dot-source from run-kyty.ps1. The caller owns the target and its timeout policy.
function Wait-KytyHeartbeatStacks {
    param(
        [System.Diagnostics.Process]$Process,
        [string]$Log,
        [string]$Cdb,
        [int]$TimeoutSeconds
    )

    $clock = [Diagnostics.Stopwatch]::StartNew()
    $limit = [long]$TimeoutSeconds * 1000
    $marker = 'SkylineVice heartbeat witness: wrote all-thread minidump '
    $suffix = ''
    $buffer = [byte[]]::new(262144)
    $stream = $null
    $capture = $null
    $seen = 0
    $started = 0
    $monitor = $true
    try {
        while ($true) {
            if ($Process.WaitForExit(0)) { return $true }
            if ($limit -gt 0 -and $clock.ElapsedMilliseconds -ge $limit) { return $false }
            $wait = 100
            if ($null -ne $capture -and $capture.HasExited) {
                if ($capture.ExitCode -ne 0) {
                    Write-Warning "Heartbeat CDB capture $started exited with code $($capture.ExitCode). See $Log.heartbeat-$started.err"
                }
                $capture.Dispose()
                $capture = $null
            }

            if ($monitor -and $seen -lt 4) {
                try {
                    if ($null -eq $stream) {
                        $path = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath("$Log.err")
                        $stream = [IO.File]::Open($path, [IO.FileMode]::Open, [IO.FileAccess]::Read,
                            [IO.FileShare]::ReadWrite -bor [IO.FileShare]::Delete)
                    }
                    # The witness prints this ASCII prefix once per successful dump.
                    # Carry a split prefix across reads without buffering whole lines.
                    $count = $stream.Read($buffer, 0, $buffer.Length)
                    if ($count -gt 0) {
                        $text = $suffix + [Text.Encoding]::ASCII.GetString($buffer, 0, $count)
                        $offset = 0
                        while ($seen -lt 4) {
                            $index = $text.IndexOf($marker, $offset, [StringComparison]::Ordinal)
                            if ($index -lt 0) { break }
                            $seen++
                            $offset = $index + $marker.Length
                        }
                        $suffix = $text.Substring([Math]::Max($offset, $text.Length - $marker.Length + 1))
                        if ($count -eq $buffer.Length) { $wait = 0 }
                    }
                } catch [IO.FileNotFoundException] {
                    # Redirection can create the log after the first poll.
                } catch {
                    Write-Warning "Cannot monitor heartbeat dumps in $Log.err. $_"
                    $monitor = $false
                }
            }

            # Keep dumps queued while a previous debugger is attached. Never
            # wait on CDB at the expense of the original process deadline.
            if ($null -eq $capture -and $started -lt $seen) {
                if ($Process.WaitForExit(0)) { return $true }
                if ($limit -gt 0 -and $clock.ElapsedMilliseconds -ge $limit) { return $false }
                $started++
                $arguments = '-pvr -p {0} -c "lm;~*kn 40;q"' -f $Process.Id
                try {
                    $capture = Start-Process -FilePath $Cdb -ArgumentList $arguments -WindowStyle Hidden `
                        -RedirectStandardOutput "$Log.heartbeat-$started.txt" `
                        -RedirectStandardError "$Log.heartbeat-$started.err" -PassThru -ErrorAction Stop
                } catch {
                    Write-Warning "Could not start heartbeat CDB capture $started. $_"
                }
            }
            if ($limit -gt 0) {
                $remaining = $limit - $clock.ElapsedMilliseconds
                if ($remaining -le 0) { return $Process.WaitForExit(0) }
                if ($remaining -lt $wait) { $wait = [int]$remaining }
            }
            if ($Process.WaitForExit($wait)) { return $true }
        }
    } finally {
        if ($null -ne $stream) { $stream.Dispose() }
        if ($null -ne $capture) { $capture.Dispose() }
    }
}
