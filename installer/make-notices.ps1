# Writes THIRD-PARTY-NOTICES.txt: the license and notice files of every library BurnWorks is built with, taken
# from the libraries' own source folders that cargo has already downloaded (nothing is fetched here).
# Run from anywhere:  powershell -ExecutionPolicy Bypass -File installer\make-notices.ps1
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
Push-Location $root
try {
    $meta = cargo metadata --format-version 1 --locked --filter-platform x86_64-pc-windows-msvc | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw "cargo metadata failed." }
    $members = @($meta.workspace_members)
    $used = @{}; foreach ($n in $meta.resolve.nodes) { $used[$n.id] = $true }
    $pkgs = $meta.packages | Where-Object { $used[$_.id] -and ($members -notcontains $_.id) } | Sort-Object name, version
    $out = New-Object System.Text.StringBuilder
    [void]$out.AppendLine("Third-party notices")
    [void]$out.AppendLine("===================")
    [void]$out.AppendLine("")
    [void]$out.AppendLine("BurnWorks is built with the open-source libraries below. Each keeps its own license, shown with it.")
    [void]$out.AppendLine("BurnWorks's own license is in the LICENSE file. The Rust standard library is also built in; it is")
    [void]$out.AppendLine("licensed under MIT OR Apache-2.0 (https://github.com/rust-lang/rust).")
    $missing = @()
    foreach ($p in $pkgs) {
        $dir = Split-Path -Parent $p.manifest_path
        $files = @(Get-ChildItem $dir -File | Where-Object { $_.Name -match '^(LICEN[CS]E|COPYING|NOTICE|UNLICENSE|COPYRIGHT)' } | Sort-Object Name)
        # Bundled fonts and similar keep their license files in a subfolder (for example fonts\OFL.txt).
        $files += @(Get-ChildItem $dir -Directory | Where-Object { $_.Name -notmatch '^(src|tests?|benches|examples|target|\.)' } | ForEach-Object { Get-ChildItem $_.FullName -Recurse -File } | Where-Object { $_.Name -match '(?i)(licen[cs]e|^OFL|^UFL|^COPYING|^NOTICE)' } | Sort-Object FullName)
        [void]$out.AppendLine("")
        [void]$out.AppendLine(("-" * 78))
        [void]$out.AppendLine("$($p.name) $($p.version)")
        [void]$out.AppendLine("License: $($p.license)")
        if ($p.authors) { [void]$out.AppendLine("Authors: $(@($p.authors) -join ', ')") }
        if ($p.repository) { [void]$out.AppendLine("Source: $($p.repository)") }
        if (-not $files) { [void]$out.AppendLine("(This package ships no license file; its license is the one named above.)"); $missing += "$($p.name) $($p.version)" }
        foreach ($f in $files) {
            [void]$out.AppendLine("")
            [void]$out.AppendLine("--- $($f.FullName.Substring($dir.Length + 1)) ---")
            [void]$out.AppendLine(([IO.File]::ReadAllText($f.FullName)).TrimEnd())
        }
    }
    # Packages without a license file only name their license, so the standard texts are given once here, copied
    # from other packages above that ship them.
    [void]$out.AppendLine("")
    [void]$out.AppendLine(("=" * 78))
    [void]$out.AppendLine("Standard license texts, for the packages above that name a license but ship no license file")
    foreach ($std in @(@("MIT", '^LICEN[CS]E[-_.]MIT'), @("Apache-2.0", '^LICEN[CS]E[-_.]APACHE'), @("BSL-1.0", '^LICEN[CS]E'))) {
        $from = $pkgs | Where-Object { ($_.license -split '[^\w.-]+') -contains $std[0] } | ForEach-Object {
            Get-ChildItem (Split-Path -Parent $_.manifest_path) -File | Where-Object { $_.Name -match $std[1] } | Select-Object -First 1
        } | Select-Object -First 1
        if (-not $from) { throw "No package ships the $($std[0]) text." }
        [void]$out.AppendLine("")
        [void]$out.AppendLine(("-" * 78))
        [void]$out.AppendLine("$($std[0])")
        [void]$out.AppendLine("")
        [void]$out.AppendLine(([IO.File]::ReadAllText($from.FullName)).TrimEnd())
    }
    $text = $out.ToString()
    # A library folder path must never end up in the file (it would hold the builder's user name).
    if ($text.IndexOf($env:USERPROFILE, [StringComparison]::OrdinalIgnoreCase) -ge 0) { throw "A local folder path got into the notices." }
    [IO.File]::WriteAllText((Join-Path $root "THIRD-PARTY-NOTICES.txt"), $text, (New-Object System.Text.UTF8Encoding $false))
    "Wrote THIRD-PARTY-NOTICES.txt: $($pkgs.Count) libraries, $($missing.Count) without a license file."
    if ($missing) { "Without a license file: $($missing -join ', ')" }
} finally { Pop-Location }
