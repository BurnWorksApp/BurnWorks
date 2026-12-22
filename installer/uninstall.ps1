# BurnWorks uninstaller. Removes the program, its shortcuts and its Windows entries. Your designs, and BurnWorks's
# own settings (materials, macros, devices), are kept.
# -Silent (QuietUninstallString, used by winget) asks nothing and shows nothing; it gives up (exit 1) if BurnWorks is open.
param([switch]$Silent)
$ErrorActionPreference = "SilentlyContinue"
Add-Type -AssemblyName PresentationFramework
$dir = Split-Path -Parent $MyInvocation.MyCommand.Path
if (Get-Process -Name BurnWorks) { if (-not $Silent) { [System.Windows.MessageBox]::Show("Please close BurnWorks first (save your work), then uninstall again.", "Uninstall BurnWorks", "OK", "Warning") | Out-Null }; exit 1 }
if (-not $Silent -and [System.Windows.MessageBox]::Show("Remove BurnWorks from this PC?`n`nYour project files and BurnWorks's saved settings (materials, macros, devices) are kept.", "Uninstall BurnWorks", "YesNo", "Question") -ne "Yes") { exit 0 }
Remove-Item -Recurse -Force (Join-Path ([Environment]::GetFolderPath("Programs")) "BurnWorks")
Remove-Item -Force (Join-Path ([Environment]::GetFolderPath("Desktop")) "BurnWorks.lnk")
Remove-Item -Recurse -Force "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\BurnWorks"
if ((Get-Item "HKCU:\Software\Classes\.bcraft").GetValue("") -eq "BurnWorks.Project") { Remove-Item -Recurse -Force "HKCU:\Software\Classes\.bcraft" }
Remove-Item -Recurse -Force "HKCU:\Software\Classes\BurnWorks.Project"
# The program folder is removed a moment after this script ends (it is running from there). Only ever a folder that
# is BurnWorks's own program folder (named BurnWorks, with BurnWorks.exe in it), never wherever else this file was run.
$own = (Split-Path -Leaf $dir) -eq "BurnWorks" -and (Test-Path (Join-Path $dir "BurnWorks.exe")) -and ($dir -like "$env:LOCALAPPDATA\Programs\*")
if ($own) { Start-Process -WindowStyle Hidden cmd.exe -ArgumentList "/c timeout /t 2 >nul & rmdir /s /q `"$dir`"" }
if (-not $Silent) { [System.Windows.MessageBox]::Show("BurnWorks has been removed.", "Uninstall BurnWorks", "OK", "Information") | Out-Null }
