$ErrorActionPreference = 'Stop'
$executable = (Resolve-Path "$PSScriptRoot\..\nfa.exe").Path
$started = @()

Add-Type @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class LoaderWindows {
    private delegate bool Callback(IntPtr hwnd, IntPtr arg);
    [DllImport("user32.dll")] private static extern bool EnumWindows(Callback callback, IntPtr arg);
    [DllImport("user32.dll")] private static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] private static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)]
    private static extern int GetWindowText(IntPtr hwnd, StringBuilder text, int size);
    public static int Count(int processId) {
        int count = 0;
        EnumWindows((hwnd, arg) => {
            uint pid;
            GetWindowThreadProcessId(hwnd, out pid);
            if (pid == processId && IsWindowVisible(hwnd)) {
                var title = new StringBuilder(256);
                GetWindowText(hwnd, title, title.Capacity);
                if (title.ToString() == "NFA Loader") count++;
            }
            return true;
        }, IntPtr.Zero);
        return count;
    }
}
'@

try {
    $started += Start-Process -FilePath $executable -PassThru
    $started += Start-Process -FilePath $executable -PassThru
    $deadline = [DateTime]::UtcNow.AddSeconds(30)
    do {
        Start-Sleep -Milliseconds 250
        $running = @($started | Where-Object { -not $_.HasExited })
        if ($running.Count -eq 1 -and [LoaderWindows]::Count($running[0].Id) -eq 1) { break }
        if ($running.Count -eq 0) { throw 'No instance survived startup.' }
    } while ([DateTime]::UtcNow -lt $deadline)
    if ($running.Count -ne 1) { throw 'Two processes survived startup.' }
    $first = $running[0]
    $again = Start-Process -FilePath $executable -PassThru
    $started += $again
    if (-not $again.WaitForExit(15000)) { throw 'A later launch did not exit.' }
    Start-Sleep -Seconds 1
    if ($first.HasExited -or [LoaderWindows]::Count($first.Id) -ne 1) {
        throw 'Expected one visible NFA Loader window in the surviving process.'
    }
    Write-Host 'One loader window survived concurrent and repeated starts.'
} finally {
    foreach ($process in $started) {
        if (-not $process.HasExited) {
            [void]$process.CloseMainWindow()
            if (-not $process.WaitForExit(3000)) { $process.Kill() }
        }
    }
}
