# Troubleshooting

Most messages in BurnCraft end with **How to fix it**. Start there. If that does not help, look below, then [ask a question](https://github.com/burncraftapp/BurnCraft/discussions) or [report a problem](https://github.com/burncraftapp/BurnCraft/issues/new?template=problem.yml).

## Installing

**"Windows protected your PC" or "Unknown publisher"**
BurnCraft is not signed with a paid certificate. Click More info > Run anyway. See [Installing](installing.md).

## Connecting

**Find my laser shows nothing**
- Check the laser is switched on and the USB cable is plugged in. Try another cable: some cables only charge and carry no data.
- Install the CH340 driver (most diode lasers use this chip), then unplug and replug the laser.
- Close any other laser program: only one program can use the USB port at a time.

**The Laser panel stays on "waiting for settings" or shows a "not ready" bar**
BurnCraft reads the bed size, top speed and 100% power value from the laser before anything can burn. The bar says what is missing and what to do. Usually: wait a few seconds, or Disconnect and Connect again.

**BurnCraft says laser mode ($32) is off**
In Laser Tools > Machine Settings, `$32` must be `1`. With laser mode off, a GRBL laser stays on at full power while it slows down at corners, so BurnCraft refuses to burn.

## Framing and burning

**Framing at low power shows no light**
Most diode lasers show nothing below about 1% power. Framing power is kept at 0.5% or less between sessions, so raise it in Device Settings each time if you need a visible dot, or frame with the laser off and watch the head.

**The design is far too big or too small after importing**
The file's units were read wrongly. The Check-up offers ×25.4, ÷25.4 and other size fixes. Edit > Settings > Import sets how files without units are read.

**Text from my drawing program did not come in**
BurnCraft reads outlines, not fonts. In the program that made the file, turn the text into outlines (Illustrator: Type > Create Outlines; Inkscape: Path > Object to Path), then save again.

**The job stopped partway**
After you press Clear the stop, BurnCraft can carry on from a little before where it stopped: Laser panel > Continue the stopped burn. Use Align first to check the material has not moved.

**The job took longer than the estimate**
BurnCraft learns from each finished job on your laser and corrects later estimates.

## Collecting information for a problem report

- **Help > Troubleshooting > Enable Debug Log**: choose where to save the log (Documents is fine). The title bar shows `[DEBUG LOG ON]` until you turn it off in the same menu. Do what went wrong again, then turn it off and attach the file to your report.
- **Help > Troubleshooting > Make a Support File**: saves your settings and the laser's recent messages in one text file. Look through it before you attach it; it holds nothing else.
- **Help > Troubleshooting > Performance** shows how fast the screen updates and how many shapes and points the design has, if BurnCraft feels slow.
