# Installing BurnCraft

BurnCraft runs on Windows 10 and 11 (64-bit).

## Install

1. Open [the newest release](https://github.com/burncraftapp/BurnCraft/releases/latest) and download `BurnCraft-Setup-<version>.exe` under **Assets**.
2. Run it.
3. Windows may show **"Windows protected your PC"** or **"Unknown publisher"**. This is because BurnCraft is not signed with a paid certificate. Click **More info**, then **Run anyway**.
   - To check the file is the real one, compare its SHA-256 with the one listed in the release notes. In PowerShell: `Get-FileHash BurnCraft-Setup-<version>.exe`
4. Choose your shortcuts (Start menu, desktop) and click Install.
5. BurnCraft opens when Setup finishes, with Getting Started.

## Connect your laser

1. Plug in the USB cable and switch the laser on.
2. In BurnCraft: Laser Tools > Manage Devices > **Find my laser**. A laser usually shows as a CH340 or CP210x device.
3. If nothing shows, Windows needs the laser's USB driver. Most lasers use a CH340 chip: install WCH's CH340 driver (Windows Update often does it by itself), then unplug and replug the laser.
4. Choose the port and the device in the Laser panel and press Connect. The Laser panel says **Ready** once BurnCraft has read the laser's settings.

No laser yet? Press **Connect to PRACTICE laser** in the Laser panel. It behaves like a real laser at real speed, but nothing is sent to any hardware.

## Set Windows not to sleep

Settings > System > Power > "Make my device sleep after" (plugged in): **Never**. If Windows sleeps during a job, the USB link stops.

## Update

Help > **Get the Newest Version** opens the newest release. Download it and run it: Setup sees the version you have and updates it. Your settings, materials and projects are kept.

## Uninstall

Windows Settings > Apps > Installed apps > BurnCraft > Uninstall.

Your settings stay in `%APPDATA%\BurnCraftv2` in case you install again. Delete that folder to remove them too.
