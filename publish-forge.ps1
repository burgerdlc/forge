param(
    [string]$Binary = (Join-Path $PSScriptRoot 'target\release\forge.exe')
)

$outputDir = Join-Path $PSScriptRoot 'releases'
New-Item -ItemType Directory -Path $outputDir -Force | Out-Null
$desktop = [Environment]::GetFolderPath('Desktop')
$shortcutPath = Join-Path $desktop 'Forge.lnk'
$project = Join-Path $desktop 'furry'

if (-not (Test-Path -LiteralPath $Binary -PathType Leaf)) {
    throw "Собранный exe не найден: $Binary"
}

# A running exe may be locked by Windows. Publish each build under a new name,
# then atomically repoint the one permanent desktop shortcut.
$stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$destination = Join-Path $outputDir "Forge-$stamp.exe"
Copy-Item -LiteralPath $Binary -Destination $destination

$shell = New-Object -ComObject WScript.Shell
$shortcut = $shell.CreateShortcut($shortcutPath)
$shortcut.TargetPath = $destination
$shortcut.Arguments = ('"{0}" --sync' -f $project)
$shortcut.WorkingDirectory = $project
$shortcut.IconLocation = "$destination,0"
$shortcut.Save()

Write-Output $destination
Write-Output $shortcutPath
