# llmnpu Panel desktop shortcut (Windows 11 ARM64)
$ErrorActionPreference = "Stop"
$Target = Join-Path $env:USERPROFILE "llmnpu\scripts\windows\start_all.bat"
if (-not (Test-Path $Target)) {
    $Target = Join-Path $env:USERPROFILE "llmnpu\llmnpu_panel.bat"
}
$WorkDir = Join-Path $env:USERPROFILE "llmnpu"
$Desktop = [Environment]::GetFolderPath("Desktop")
$LinkPath = Join-Path $Desktop "llmnpu Panel.lnk"
$Wsh = New-Object -ComObject WScript.Shell
$Link = $Wsh.CreateShortcut($LinkPath)
$Link.TargetPath = $Target
$Link.WorkingDirectory = $WorkDir
$Link.Description = "llmnpu Panel"
$Link.WindowStyle = 1
$Link.Save()
Write-Host "Shortcut created: $LinkPath -> $Target"
