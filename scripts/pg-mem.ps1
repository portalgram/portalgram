# Prints Working Set, Private Working Set and Private Bytes of a process.
# Usage: pwsh scripts/pg-mem.ps1 [-Name quill]
param([string]$Name = "quill")
Get-Process $Name | ForEach-Object {
    $perf = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter "IDProcess=$($_.Id)"
    "{0} PID {1}: WorkingSet {2:N1} MB | PrivateWS {3:N1} MB | PrivateBytes {4:N1} MB" -f `
        $_.ProcessName, $_.Id, ($_.WorkingSet64 / 1MB), ($perf.WorkingSetPrivate / 1MB), ($_.PrivateMemorySize64 / 1MB)
}
