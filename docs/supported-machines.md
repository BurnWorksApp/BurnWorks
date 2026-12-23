# Supported lasers

Which lasers BurnWorks can drive today, and how far each one has been tested. BurnWorks is in beta: try every new job at low power on scrap first.

Every controller goes through the same safety layer: a STOP that works at any moment, power never above 100%, nothing outside the bed, and nothing burns until the laser has reported its bed size, top speed and 100% power value. A controller BurnWorks cannot stop reliably is refused outright: nothing is sent to it.

| Laser or controller | How it connects | Status |
|---|---|---|
| GRBL 1.1 (most hobby diode lasers with a GRBL board, such as Elegoo, Ortur, Atomstack and Sculpfun) | USB cable (serial) | **Works.** BurnWorks is made for GRBL 1.1 and tested on real GRBL diode lasers |
| grblHAL, FluidNC | USB cable (serial) | **Should work:** same language as GRBL 1.1, less tested. Please report how it goes |
| Ruida CO2 controllers (RDC6442, RDC6445, RDC6332 and close relatives) | Network cable | **Experimental, not yet tried on a real laser.** Use the laser-off connection test first (below) |
| Marlin lasers built with the emergency parser | USB cable (serial) | **Experimental, not yet tried on a real laser.** You type in the bed size, top speed and 100% power value |
| K40 with the M2 Nano board | USB (CH341PAR driver) | **Experimental, laser stays off** until it has been checked on a real K40: Home, moving and framing only |
| Galvo lasers on LMC boards (fiber, UV, CO2 galvo) | USB (WinUSB driver) | **Experimental, red light only** until it has been checked on a real galvo |
| LaserPecker LX1 | USB cable | **Experimental, laser stays off** until it has been checked on a real LX1: moving and framing only |
| LaserPecker LP1 to LP4 | Bluetooth, or the maker's own language | Not supported |
| Smoothieware | USB cable | Recognised and refused (nothing is sent). Its Ctrl-X stop looks usable on paper; support needs a tester to confirm the laser output switches off when it halts |
| GRBL older than 1.1, Marlin without the emergency parser | USB cable | Recognised and refused: STOP cannot be relied on |

## Laser-off connection test (Ruida)

Laser panel > CO2 laser on the network > **Test the connection (laser stays off)**. BurnWorks asks the controller who it is, its status, where the head is and how big the bed is, then shows what it found. It only reads: the beam stays off and nothing moves. Press **Copy text** to paste the result into a report.

## Help test your laser

If you have one of the experimental lasers, a test report helps more than anything else. See [Testing BurnWorks on your laser](testing-your-laser.md).
