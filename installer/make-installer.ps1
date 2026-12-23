# Builds dist\BurnWorks-Setup-<version>.exe with Windows' own IExpress (nothing to install). The version comes from
# Cargo.toml. An installer is never rebuilt under a version that already exists: raise the version (and add it to
# CHANGELOG.md) first, so two different builds can never have the same number. -Replace rebuilds the same version
# only while it has not been handed out yet.
# Run from anywhere:  powershell -ExecutionPolicy Bypass -File installer\make-installer.ps1
param([switch]$Replace)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
# At most 4 compile jobs at once: 12 at once ran this PC low on memory (2026-12-14).
if (-not $env:CARGO_BUILD_JOBS) { $env:CARGO_BUILD_JOBS = "4" }
Push-Location $root
try {
    $version = (Select-String -Path "Cargo.toml" -Pattern '^version = "(\d+\.\d+\.\d+)"').Matches[0].Groups[1].Value
    if (-not $version) { throw "No version found in Cargo.toml." }
    if (-not (Select-String -Path "CHANGELOG.md" -Pattern "^## $([regex]::Escape($version))\b" -Quiet)) { throw "CHANGELOG.md has no entry for $version. Add one first." }
    # "$name?" inside a PowerShell string reads a variable called "name?" and prints nothing; write "${name}?".
    $bad = Select-String -Path "installer\install.ps1", "installer\uninstall.ps1" -Pattern '\$[A-Za-z_]\w*\?' | Where-Object { $_.Line -notmatch '^\s*#' }
    if ($bad) { throw "Installer text would lose a value: $($bad[0].Filename) line $($bad[0].LineNumber). Write `${name}? instead of `$name?." }
    # The stage of this build (alpha, beta or release) is set once, in Cargo.toml under [workspace.metadata.burnworks].
    $channel = (Select-String -Path "Cargo.toml" -Pattern '^channel = "(alpha|beta|release)"').Matches[0].Groups[1].Value
    if (-not $channel) { throw "No channel (alpha, beta or release) found in Cargo.toml." }
    $label = if ($channel -eq "release") { "" } else { "-$channel" }
    $target = Join-Path $root "dist\BurnWorks-Setup-$version$label.exe"
    # A version number is used once, whatever its stage (older installers were renamed with -alpha).
    $taken = @(Get-ChildItem (Join-Path $root "dist") -File -ErrorAction SilentlyContinue | Where-Object { $_.Name -match "^BurnWorks-Setup-$([regex]::Escape($version))(-\w+)?\.exe$" })
    if ($taken -and -not $Replace) { throw "dist\$($taken[0].Name) already exists. Raise the version in Cargo.toml (and CHANGELOG.md) for a new build, or use -Replace if $version was never handed out." }
    # Rust stores the folders it was built from inside the program (for its error messages). Swap them for neutral
    # names so BurnWorks.exe never carries the builder's Windows user name or folders. RUSTFLAGS replaces the
    # rustflags in .cargo\config.toml, so the static C runtime setting is repeated here.
    $env:RUSTFLAGS = "-C target-feature=+crt-static --remap-path-prefix=$env:USERPROFILE=~ --remap-path-prefix=$root=burnworks"
    $env:CARGO_TARGET_DIR = Join-Path $root "target"   # packed from here below, whatever folder the caller builds in
    cargo build --release -p burnworks-app
    if ($LASTEXITCODE -ne 0) { throw "The release build failed." }
    # Checked before packing, so an installer never holds an older program.
    $exeVer = (Get-Item "target\release\BurnWorks.exe").VersionInfo.ProductVersion
    if ($exeVer -ne $version) { throw "BurnWorks.exe says version '$exeVer', Cargo.toml says $version." }
    $exeText = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes((Join-Path $root "target\release\BurnWorks.exe")))
    # The user name is looked for as a folder (\name\ or /name/), because short names also occur inside ordinary
    # words in the libraries.
    foreach ($private in @("\$env:USERNAME\", "/$env:USERNAME/", $env:USERPROFILE, $root)) {
        if ($exeText.IndexOf($private, [StringComparison]::OrdinalIgnoreCase) -ge 0) { throw "BurnWorks.exe still contains '$private'. It was not built with the neutral folder names; do not hand it out." }
    }
    $stage = Join-Path $root "target\installer-files"
    Remove-Item -Recurse -Force $stage -ErrorAction SilentlyContinue
    New-Item -ItemType Directory -Force $stage | Out-Null
    & (Join-Path $root "installer\make-notices.ps1")
    Copy-Item "target\release\BurnWorks.exe", "installer\install.cmd", "installer\install.ps1", "installer\uninstall.ps1", "assets\burnworks.ico", "CHANGELOG.md", "LICENSE", "THIRD-PARTY-NOTICES.txt" $stage
    New-Item -ItemType Directory -Force (Join-Path $root "dist") | Out-Null
    $files = Get-ChildItem $stage -File | Select-Object -ExpandProperty Name
    $strings = ($files | ForEach-Object -Begin { $i = 0 } -Process { "FILE$i=`"$_`""; $i++ }) -join "`r`n"
    $list = (0..($files.Count - 1) | ForEach-Object { "%FILE$_%=" }) -join "`r`n"
    $sed = @"
[Version]
Class=IEXPRESS
SEDVersion=3
[Options]
PackagePurpose=InstallApp
ShowInstallProgramWindow=1
HideExtractAnimation=1
UseLongFileName=1
InsideCompressed=0
CAB_FixedSize=0
CAB_ResvCodeSigning=0
RebootMode=N
InstallPrompt=%InstallPrompt%
DisplayLicense=%DisplayLicense%
FinishMessage=%FinishMessage%
TargetName=%TargetName%
FriendlyName=%FriendlyName%
AppLaunched=%AppLaunched%
PostInstallCmd=%PostInstallCmd%
AdminQuietInstCmd=%AdminQuietInstCmd%
UserQuietInstCmd=%UserQuietInstCmd%
SourceFiles=SourceFiles
[Strings]
InstallPrompt=
DisplayLicense=
FinishMessage=
TargetName=$target
FriendlyName=BurnWorks $version$(if ($label) { " " + (Get-Culture).TextInfo.ToTitleCase($channel) }) Setup
AppLaunched=cmd /c install.cmd
PostInstallCmd=<None>
AdminQuietInstCmd=cmd /c install.cmd -Silent
UserQuietInstCmd=cmd /c install.cmd -Silent
$strings
[SourceFiles]
SourceFiles0=$stage\
[SourceFiles0]
$list
"@
    $sedPath = Join-Path $root "target\burnworks.sed"   # IExpress fails on paths containing ".."
    Set-Content -Path $sedPath -Value $sed -Encoding ASCII
    # IExpress now and then makes the cabinet and then quits (exit code 1) without the installer, even with the same
    # files that work on the next try (2026-12-23): try up to 5 times, clearing its leftovers in between.
    $tmp = Join-Path (Split-Path $target) ("~" + [IO.Path]::GetFileNameWithoutExtension($target))
    for ($try = 1; $try -le 5; $try++) {
        Remove-Item $target, "$tmp.CAB", "$tmp.DDF" -ErrorAction SilentlyContinue
        $p = Start-Process -FilePath "$env:SystemRoot\System32\iexpress.exe" -ArgumentList "/N", "/Q", $sedPath -Wait -PassThru   # IExpress does not accept a quoted path
        # IExpress can hand the work on and return early: wait for the file to appear and stop growing.
        $last = -1; for ($k = 0; $k -lt 240; $k++) { Start-Sleep -Milliseconds 500; if (Test-Path $target) { $n = (Get-Item $target).Length; if ($n -gt 0 -and $n -eq $last) { break }; $last = $n } elseif ($p.HasExited -and $p.ExitCode -ne 0 -and $k -gt 10) { break } }
        if (Test-Path $target) { break }
        "IExpress try $try did not make the installer (exit code $($p.ExitCode))"
    }
    Remove-Item "$tmp.CAB", "$tmp.DDF" -ErrorAction SilentlyContinue
    if (-not (Test-Path $target)) { throw "IExpress did not make the installer." }
    "Made $target ($([math]::Round((Get-Item $target).Length / 1MB, 1)) MB)"
} finally { Pop-Location }
