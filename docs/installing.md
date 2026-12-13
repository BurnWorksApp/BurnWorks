# Installing BurnWorks

BurnWorks runs on Windows 10 and 11 (64-bit).

## Install

No programming or compiling is needed: Setup is a normal Windows installer.

1. **[Download BurnWorks-Setup.exe](https://github.com/BurnWorksApp/BurnWorks/releases/latest/download/BurnWorks-Setup.exe)**. This link always gets the newest version. (Each [release](https://github.com/BurnWorksApp/BurnWorks/releases/latest) also lists it under **Assets**, with its version in the name.)
2. Open the downloaded file from your **Downloads** folder. If your browser asks whether to keep it, choose **Keep**.
3. Windows may show **"Windows protected your PC"** or **"Unknown publisher"**. This is because BurnWorks is not signed with a paid certificate. Click **More info**, then **Run anyway**.
   - To check the file is the real one, compare its SHA-256 with the one listed in the release notes. In PowerShell: `Get-FileHash BurnWorks-Setup-<version>.exe`
4. Choose your shortcuts (Start menu, desktop) and click Install.
5. BurnWorks opens when Setup finishes, with Getting Started.

## Connect your laser

1. Plug in the USB cable and switch the laser on.
2. In BurnWorks: Laser Tools > Manage Devices > **Find my laser**. A laser usually shows as a CH340 or CP210x device.
3. If nothing shows, Windows needs the laser's USB driver. Most lasers use a CH340 chip: install WCH's CH340 driver (Windows Update often does it by itself), then unplug and replug the laser.
4. Choose the port and the device in the Laser panel and press Connect. The Laser panel says **Ready** once BurnWorks has read the laser's settings.

No laser yet? Press **Connect to PRACTICE laser** in the Laser panel. It behaves like a real laser at real speed, but nothing is sent to any hardware.

## Set Windows not to sleep

Settings > System > Power > "Make my device sleep after" (plugged in): **Never**. If Windows sleeps during a job, the USB link stops.

## Update

Help > **Update BurnWorks** checks for a newer version and installs it. Or download Setup again from the link above and run it: Setup sees the version you have and updates it. Your settings, materials and projects are kept.

## Uninstall

Windows Settings > Apps > Installed apps > BurnWorks > Uninstall.

Your settings stay in `%APPDATA%\BurnWorks` in case you install again. Delete that folder to remove them too. (If you used BurnWorks when it was called BurnCraft, the old settings are in `%APPDATA%\BurnCraftv2`.)
