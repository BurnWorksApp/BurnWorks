# BurnWorks installer (runs from BurnWorks-Setup.exe). Installs for this Windows user only; no administrator needed.
# -Test installs into a temporary folder without shortcuts, registry entries or messages (used to check the installer).
# -Silent installs with no windows at all (BurnWorks-Setup.exe /Q, used by winget): last time's shortcut choices, or
# Start menu + desktop on a first install; BurnWorks is not started. An open BurnWorks is asked to close; if it stays
# open (unsaved work, or a job running) Setup gives up with exit code 1 and changes nothing.
param([switch]$Test, [switch]$Silent, [string]$Target = "")
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName PresentationFramework
function Say($text, $buttons = "OK", $icon = "Information") { if ($Test) { return "Yes" }; if ($Silent) { return $(if ($buttons -eq "RetryCancel") { "Cancel" } else { "OK" }) }; [System.Windows.MessageBox]::Show($text, "BurnWorks Setup", $buttons, $icon) }

# The install question with tick boxes for the shortcuts. Returns the choices, or $null for Cancel.
function Choose($text, $icon, [bool]$menu, [bool]$desk) {
    $w = New-Object System.Windows.Window
    $w.Title = "BurnWorks Setup"; $w.SizeToContent = "WidthAndHeight"; $w.ResizeMode = "NoResize"; $w.WindowStartupLocation = "CenterScreen"; $w.Topmost = $true
    $p = New-Object System.Windows.Controls.StackPanel; $p.Margin = "18"; $p.MaxWidth = 520
    $t = New-Object System.Windows.Controls.TextBlock; $t.Text = $text; $t.TextWrapping = "Wrap"; $t.Margin = "0,0,0,14"
    if ($icon -eq "Warning") { $t.Foreground = "DarkRed" }
    $p.Children.Add($t) | Out-Null
    $h = New-Object System.Windows.Controls.TextBlock; $h.Text = "Shortcuts:"; $h.FontWeight = "Bold"; $h.Margin = "0,0,0,6"; $p.Children.Add($h) | Out-Null
    $box = { param($label, $on) $c = New-Object System.Windows.Controls.CheckBox; $c.Content = $label; $c.IsChecked = $on; $c.Margin = "0,0,0,6"; $p.Children.Add($c) | Out-Null; $c }
    $cm = & $box "Add BurnWorks to the Start menu (with 'BurnWorks (practice laser)')" $menu
    $cd = & $box "Put a BurnWorks icon on the desktop" $desk
    $cr = & $box "Open BurnWorks when Setup finishes" $true
    $b = New-Object System.Windows.Controls.StackPanel; $b.Orientation = "Horizontal"; $b.HorizontalAlignment = "Right"; $b.Margin = "0,12,0,0"
    $ok = New-Object System.Windows.Controls.Button; $ok.Content = "Install"; $ok.MinWidth = 90; $ok.Margin = "0,0,8,0"; $ok.IsDefault = $true
    $no = New-Object System.Windows.Controls.Button; $no.Content = "Cancel"; $no.MinWidth = 90; $no.IsCancel = $true
    $ok.Add_Click({ $w.DialogResult = $true }); $b.Children.Add($ok) | Out-Null; $b.Children.Add($no) | Out-Null; $p.Children.Add($b) | Out-Null
    $w.Content = $p
    if (-not $w.ShowDialog()) { return $null }
    @{ Menu = [bool]$cm.IsChecked; Desk = [bool]$cd.IsChecked; Run = [bool]$cr.IsChecked }
}

$src = Split-Path -Parent $MyInvocation.MyCommand.Path
$dst = if ($Target) { $Target } else { Join-Path $env:LOCALAPPDATA "Programs\BurnWorks" }
try {
    # BurnWorks open: offer to close it. BurnWorks asks to save unsaved work itself, and refuses to close while the
    # laser may be on; Setup waits for it and never forces it closed.
    # Before 0.23.0 the program was called BurnCraft (BurnCraft.exe): that is closed the same way, then replaced.
    $oldKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\BurnCraft"
    while (-not $Test -and ($running = @(Get-Process -Name BurnWorks, BurnCraft -ErrorAction SilentlyContinue))) {
        $ans = Say "BurnWorks is open.`n`nSetup will close it for you. If you have unsaved work, BurnWorks asks whether to save it first.`n`nIf the laser is running a job, let it finish first: BurnWorks will not close during a job.`n`nClose BurnWorks and continue?" "OKCancel" "Question"
        if ("$ans" -ne "OK") { exit 1 }
        foreach ($p in $running) { [void]$p.CloseMainWindow() }
        $until = (Get-Date).AddMinutes(3)
        while ((Get-Process -Name BurnWorks, BurnCraft -ErrorAction SilentlyContinue) -and (Get-Date) -lt $until) { Start-Sleep -Milliseconds 500 }
        if (Get-Process -Name BurnWorks, BurnCraft -ErrorAction SilentlyContinue) {
            if ($Silent -and (Get-Process -Name BurnWorks, BurnCraft -ErrorAction SilentlyContinue)) { exit 1 }
        $again = Say "BurnWorks is still open (it may be waiting for you to save, or a job is running).`n`nHow to fix it: switch to BurnWorks, answer its question or let the job finish, then press Retry." "RetryCancel" "Warning"
            if ("$again" -ne "Retry") { exit 1 }
        }
    }
    $newVer = (Get-Item (Join-Path $src "BurnWorks.exe")).VersionInfo.ProductVersion
    $oldVer = if ($Test) { "" } else { (Get-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\BurnWorks" -ErrorAction SilentlyContinue).DisplayVersion }
    $wasCraft = if ($Test) { $null } else { Get-ItemProperty $oldKey -ErrorAction SilentlyContinue }
    if (-not $oldVer -and $wasCraft) { $oldVer = $wasCraft.DisplayVersion }
    $what = "Install BurnWorks $newVer for this Windows user?"
    $icon = "Question"
    if ($oldVer) {
        $older = $false; try { $older = [version]$newVer -lt [version]$oldVer } catch {}
        if ($older) { $what = "BurnWorks $oldVer is installed, and this is an OLDER version ($newVer).`n`nReplace $oldVer with the older ${newVer}? Only do this if you were asked to."; $icon = "Warning" }
        elseif ($oldVer -eq $newVer) { $what = "BurnWorks $newVer is already installed. Install it again (repair)?" }
        else { $what = "Update BurnWorks from $oldVer to ${newVer}?" }
        if ($wasCraft) { $what += "`n`nBurnCraft is now called BurnWorks. BurnCraft $($wasCraft.DisplayVersion) is replaced by BurnWorks: its shortcuts are swapped for BurnWorks ones." }
        $what += "`n`nYour designs and settings (materials, macros, devices) are kept."
    }
    # The owner picks the shortcuts. Last time's choices are ticked again on an update.
    $key = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\BurnWorks"
    $prev = Get-ItemProperty $key -ErrorAction SilentlyContinue
    $was = { param($n) if ($prev -and $null -ne $prev.$n) { [int]$prev.$n -eq 1 } elseif ($wasCraft -and $null -ne $wasCraft.($n.Replace("BurnWorks", "BurnCraft"))) { [int]$wasCraft.($n.Replace("BurnWorks", "BurnCraft")) -eq 1 } else { $true } }
    $pick = if ($Test) { @{ Menu = $true; Desk = $true; Run = $false } } elseif ($Silent) { @{ Menu = (& $was "BurnWorksStartMenu"); Desk = (& $was "BurnWorksDesktop"); Run = $false } } else { Choose "$what`n`nIt goes in: $dst`nIt opens .bcraft project files." $icon (& $was "BurnWorksStartMenu") (& $was "BurnWorksDesktop") }
    if (-not $pick) { exit 0 }
    New-Item -ItemType Directory -Force $dst | Out-Null
    foreach ($f in "BurnWorks.exe", "uninstall.ps1", "burnworks.ico", "CHANGELOG.md", "LICENSE", "THIRD-PARTY-NOTICES.txt") {
        $p = Join-Path $src $f
        if (Test-Path $p) { Copy-Item $p $dst -Force }
    }
    $exe = Join-Path $dst "BurnWorks.exe"
    if (-not (Test-Path $exe)) { throw "BurnWorks.exe was not copied." }
    if ($Test) { exit 0 }

    $shell = New-Object -ComObject WScript.Shell
    $menu = Join-Path ([Environment]::GetFolderPath("Programs")) "BurnWorks"
    $desk = Join-Path ([Environment]::GetFolderPath("Desktop")) "BurnWorks.lnk"
    $links = @()
    # Unticked on an update: the old shortcut goes, so the choice is what you get.
    if ($pick.Menu) {
        New-Item -ItemType Directory -Force $menu | Out-Null
        $links += @{ Path = (Join-Path $menu "BurnWorks.lnk"); Args = ""; Desc = "BurnWorks laser design and control" }
        $links += @{ Path = (Join-Path $menu "BurnWorks (practice laser).lnk"); Args = "--practice"; Desc = "BurnWorks with the practice laser (no real laser)" }
    } elseif (Test-Path $menu) { Remove-Item -Recurse -Force $menu }
    if ($pick.Desk) { $links += @{ Path = $desk; Args = ""; Desc = "BurnWorks laser design and control" } }
    elseif (Test-Path $desk) { Remove-Item -Force $desk }
    foreach ($l in $links) {
        $s = $shell.CreateShortcut($l.Path)
        $s.TargetPath = $exe; $s.Arguments = $l.Args; $s.WorkingDirectory = $dst; $s.IconLocation = "$exe,0"; $s.Description = $l.Desc
        $s.Save()
    }

    # "Installed apps" entry, with the uninstaller.
    New-Item -Force $key | Out-Null
    foreach ($n in @(@("BurnWorksStartMenu", $pick.Menu), @("BurnWorksDesktop", $pick.Desk))) { New-ItemProperty -Path $key -Name $n[0] -Value ([int]$n[1]) -PropertyType DWord -Force | Out-Null }
    foreach ($n in "BurnWorksPinStart", "BurnWorksPinTaskbar") { Remove-ItemProperty -Path $key -Name $n -ErrorAction SilentlyContinue }
    $size = [int]((Get-ChildItem $dst -Recurse | Measure-Object Length -Sum).Sum / 1KB)
    $version = (Get-Item $exe).VersionInfo.ProductVersion
    $values = @{ DisplayName = "BurnWorks"; DisplayVersion = $version; Publisher = "BurnWorks"; DisplayIcon = "$exe,0"; InstallLocation = $dst;
                 UninstallString = "powershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$dst\uninstall.ps1`"";
                 QuietUninstallString = "powershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$dst\uninstall.ps1`" -Silent" }
    foreach ($k in $values.Keys) { New-ItemProperty -Path $key -Name $k -Value $values[$k] -PropertyType String -Force | Out-Null }
    foreach ($k in "NoModify", "NoRepair") { New-ItemProperty -Path $key -Name $k -Value 1 -PropertyType DWord -Force | Out-Null }
    New-ItemProperty -Path $key -Name EstimatedSize -Value $size -PropertyType DWord -Force | Out-Null

    # The old BurnCraft install (before the new name): its shortcuts, Installed apps entry, file type and program
    # folder go, so there is one program. Only its own folder (named BurnCraft, with BurnCraft.exe in it) is removed.
    if ($wasCraft) {
        Remove-Item -Recurse -Force (Join-Path ([Environment]::GetFolderPath("Programs")) "BurnCraft") -ErrorAction SilentlyContinue
        Remove-Item -Force (Join-Path ([Environment]::GetFolderPath("Desktop")) "BurnCraft.lnk") -ErrorAction SilentlyContinue
        Remove-Item -Recurse -Force "HKCU:\Software\Classes\BurnCraft.Project" -ErrorAction SilentlyContinue
        $oldDir = $wasCraft.InstallLocation
        if ($oldDir -and (Split-Path -Leaf $oldDir) -eq "BurnCraft" -and (Test-Path (Join-Path $oldDir "BurnCraft.exe")) -and ($oldDir -like "$env:LOCALAPPDATA\Programs\*")) { Remove-Item -Recurse -Force $oldDir -ErrorAction SilentlyContinue }
        Remove-Item -Recurse -Force $oldKey -ErrorAction SilentlyContinue
    }

    # Double-clicking a .bcraft project opens it in BurnWorks.
    $cls = "HKCU:\Software\Classes"
    New-Item -Force "$cls\.bcraft" | Out-Null; Set-Item "$cls\.bcraft" -Value "BurnWorks.Project"
    New-Item -Force "$cls\BurnWorks.Project\DefaultIcon" | Out-Null; Set-Item "$cls\BurnWorks.Project" -Value "BurnWorks project"; Set-Item "$cls\BurnWorks.Project\DefaultIcon" -Value "`"$exe`",0"
    New-Item -Force "$cls\BurnWorks.Project\shell\open\command" | Out-Null; Set-Item "$cls\BurnWorks.Project\shell\open\command" -Value "`"$exe`" `"%1`""

    $where = if ($pick.Menu -and $pick.Desk) { "Start it from the Start menu or the desktop." } elseif ($pick.Menu) { "Start it from the Start menu." } elseif ($pick.Desk) { "Start it from the desktop icon." } else { "There are no shortcuts, as you chose. Start it from: $exe" }
    $practice = if ($pick.Menu) { " 'BurnWorks (practice laser)' in the Start menu starts it with the practice laser, so you can try everything without the real laser." } else { "" }
    $open = if ($pick.Run) { "`n`nBurnWorks opens when you click OK." } else { "" }
    Say "BurnWorks $newVer is installed.`n`n$where$practice`n`nTo remove it: Settings > Apps > Installed apps > BurnWorks > Uninstall.$open" | Out-Null
    # Started on its own, so BurnWorks keeps running after Setup closes.
    if ($pick.Run) { Start-Process -FilePath $exe -WorkingDirectory $dst }
} catch {
    Say "BurnWorks could not be installed:`n`n$($_.Exception.Message)`n`nNothing else was changed. Try again, or tell me what this message says." "OK" "Error" | Out-Null
    exit 1
}
