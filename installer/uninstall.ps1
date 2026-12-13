# BurnCraft uninstaller. Removes the program, its shortcuts and its Windows entries. Your designs, and BurnCraft's
# own settings (materials, macros, devices), are kept.
$ErrorActionPreference = "SilentlyContinue"
Add-Type -AssemblyName PresentationFramework
$dir = Split-Path -Parent $MyInvocation.MyCommand.Path
if (Get-Process -Name BurnCraft) { [System.Windows.MessageBox]::Show("Please close BurnCraft first (save your work), then uninstall again.", "Uninstall BurnCraft", "OK", "Warning") | Out-Null; exit 1 }
if ([System.Windows.MessageBox]::Show("Remove BurnCraft from this PC?`n`nYour project files and BurnCraft's saved settings (materials, macros, devices) are kept.", "Uninstall BurnCraft", "YesNo", "Question") -ne "Yes") { exit 0 }
Remove-Item -Recurse -Force (Join-Path ([Environment]::GetFolderPath("Programs")) "BurnCraft")
Remove-Item -Force (Join-Path ([Environment]::GetFolderPath("Desktop")) "BurnCraft.lnk")
Remove-Item -Recurse -Force "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\BurnCraft"
if ((Get-Item "HKCU:\Software\Classes\.bcraft").GetValue("") -eq "BurnCraft.Project") { Remove-Item -Recurse -Force "HKCU:\Software\Classes\.bcraft" }
Remove-Item -Recurse -Force "HKCU:\Software\Classes\BurnCraft.Project"
# The program folder is removed a moment after this script ends (it is running from there). Only ever a folder that
# is BurnCraft's own program folder (named BurnCraft, with BurnCraft.exe in it), never wherever else this file was run.
$own = (Split-Path -Leaf $dir) -eq "BurnCraft" -and (Test-Path (Join-Path $dir "BurnCraft.exe")) -and ($dir -like "$env:LOCALAPPDATA\Programs\*")
if ($own) { Start-Process -WindowStyle Hidden cmd.exe -ArgumentList "/c timeout /t 2 >nul & rmdir /s /q `"$dir`"" }
[System.Windows.MessageBox]::Show("BurnCraft has been removed.", "Uninstall BurnCraft", "OK", "Information") | Out-Null
