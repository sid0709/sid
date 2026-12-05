//! Scripts that swap the installed copy once Sid has quit. Each one restores the previous copy
//! and starts it again when the swap fails, so a failed update never leaves the user without Sid.

/// Arguments: Sid process id, installed copy, verified copy, executable inside the copy, log file.
pub(super) const POSIX: &str = r#"#!/bin/sh
exec >>"$5" 2>&1
echo "$(date) waiting for Sid $1 to quit"
while kill -0 "$1" 2>/dev/null; do sleep 0.2; done
installed="$2"
previous="$installed.previous"
rm -rf "$previous"
if mv "$installed" "$previous" && mv "$3" "$installed"; then
  rm -rf "$previous"
  echo "$(date) installed the update"
else
  echo "$(date) the update failed; keeping the previous copy"
  [ -e "$installed" ] || mv "$previous" "$installed"
fi
if [ "$(uname -s)" = "Darwin" ]; then
  open "$installed"
else
  "$installed/$4" >/dev/null 2>&1 &
fi
"#;

pub(super) const WINDOWS: &str = r#"param(
    [int]$ProcessId,
    [string]$Installed,
    [string]$Staged,
    [string]$Executable,
    [string]$Log
)
Start-Transcript -Path $Log -Append | Out-Null
$process = Get-Process -Id $ProcessId -ErrorAction SilentlyContinue
if ($process) { $process.WaitForExit() }
$previous = "${Installed}.previous"
try {
    if (Test-Path -LiteralPath $previous) { Remove-Item -LiteralPath $previous -Recurse -Force }
    Move-Item -LiteralPath $Installed -Destination $previous
    try {
        Move-Item -LiteralPath $Staged -Destination $Installed
        Remove-Item -LiteralPath $previous -Recurse -Force -ErrorAction SilentlyContinue
        Write-Output "Installed the update."
    } catch {
        Write-Output "Restoring the previous copy: $_"
        if (-not (Test-Path -LiteralPath $Installed)) { Move-Item -LiteralPath $previous -Destination $Installed }
    }
} catch {
    Write-Output "The update failed: $_"
}
Start-Process -FilePath (Join-Path -Path $Installed -ChildPath $Executable)
Stop-Transcript | Out-Null
"#;
