# Testing BurnWorks on your laser

Thank you for helping. Support for Ruida, Marlin, K40, galvo and LaserPecker lasers was written from public descriptions of how they talk and tested against pretend lasers inside BurnWorks, but not yet on real ones. A careful report from a real machine is what moves a laser from "experimental" to "works".

## Before you start

- **Stay at the laser the whole time,** with the machine's own emergency stop or power switch in reach. BurnWorks's STOP (the big red button, or F9) should work, but on an untested laser do not rely on it alone.
- Wear the right safety glasses for your laser, have the exhaust on, and keep anything that burns away from the bed.
- Use scrap material and low power for every first try.
- Write down your laser's make and model, and the controller's model (on its panel or the board).

## Step by step

Go only as far as you are comfortable. Each step is useful on its own.

1. **Connect, laser off.** Ruida: use **Test the connection (laser stays off)** first; it only reads. Others: just connect. Note what BurnWorks says it found (firmware, bed size).
2. **Status and position.** Does the Laser panel show the right state (idle, running) and a sensible head position?
3. **Moving, laser off.** Jog a few millimetres in each direction from the Move panel. Does the head go the right way and the right distance? Try Home if your laser has home switches.
4. **Framing.** Frame a small design. Does the head trace its outline in the right place, with the laser off (or at the faint framing power you set)?
5. **STOP.** Start a frame and press STOP. Does the head stop at once?
6. **First burn** (only on lasers that allow burning): a 20 mm square at low power and medium speed on scrap. Is it the right size, in the right place, and at the power you expect? Press STOP partway through a second one: does the beam go off at once?

## Sending your report

Open an issue on GitHub: [report a problem](https://github.com/burnworksapp/BurnWorks/issues/new?template=problem.yml) (or Help > Report a Problem in BurnWorks). Please include:

- your laser and controller model;
- how far you got in the steps above, and what happened at each one;
- the text of any message BurnWorks showed (every message has a **Copy text** button);
- a support file: Help > Troubleshooting > Make a Support File. It holds your versions, settings, the design's size and the laser's messages, and is saved only where you choose.

If anything moved the wrong way, burned when it should not have, or did not stop, say so first: those are fixed before anything else.
