# BurnCraft

A free laser design and control program for Windows, for GRBL diode lasers.

Draw or import a design, set power and speed per layer, frame it, and burn it, all in one program. BurnCraft never connects to the internet and collects no usage data.

> **BurnCraft is in beta.** It has been tested on the practice laser built into it and on real GRBL 1.1 diode lasers, but not on every laser. Try every new job at low power on scrap first.

## Safety first

A laser can start fires and blind you in an instant. BurnCraft adds checks, but it cannot replace you.

- **Never leave a running laser.** Stay with it from Start until it is finished and cool.
- **Wear laser glasses** made for your laser's wavelength, and keep others away.
- **Keep the laser's own power switch or emergency stop within reach.** BurnCraft's STOP (the red button on every screen, or **F9** from any program) stops the job, but no program can stop a laser it can no longer talk to, for example if the USB cable comes out.
- **Have a fire extinguisher nearby** and never burn PVC, vinyl or other chlorine plastics.
- Power is never sent above 100%, and every job is checked before it is sent, but check your settings before every job.

Read the full [safety page](docs/safety.md) before your first job.

## Download and install

1. Go to [Releases](../../releases/latest) and download `BurnCraft-Setup-<version>.exe`.
2. Run it. Windows may say "Windows protected your PC" because BurnCraft is not signed with a paid certificate: click **More info**, then **Run anyway**.
3. Setup asks which shortcuts you want and opens BurnCraft when it finishes.

To try BurnCraft without a laser, press **Connect to PRACTICE laser** in the Laser panel. It runs jobs at real speed and shows the head moving, but sends nothing to any hardware.

## User guide

Start with the [user guide](docs/README.md): safety, installing, a first job step by step, every feature, tool trays from a photo, and troubleshooting.

## What it does

- Drawing tools, text, sketches with measurements, offsets, arrays, boolean shapes, nesting
- Import SVG, DXF, PDF, AI, pictures and STL footprints
- Line, fill, outline fill and picture layers, each with its own power, speed and passes
- Material test, focus test and interval test grids
- Framing (laser off, or at very low power), with continuous framing
- Continue a stopped job from where it stopped
- Rotary, camera alignment, print and cut
- Outline objects from a photo of your tools for foam and drawer inserts
- Movable panels and toolbars, light and dark themes

See the full [features list](docs/features.md). The built-in guide (Help > Getting Started) explains each part.

## Versions

Every version is a [release](../../releases) with its installer, and [CHANGELOG.md](CHANGELOG.md) says what changed in each one. In BurnCraft, Help > Get the Newest Version opens the newest release.

## Getting help

- **Questions:** [Discussions](../../discussions)
- **Something wrong?** [Report a problem](../../issues/new?template=problem.yml). In BurnCraft, Help > Troubleshooting > Make a Support File saves your settings and the laser messages in one file you can attach.
- **Ideas:** [Request a feature](../../issues/new?template=feature_request.yml)

The same links are in BurnCraft's Help menu.

## Building from source

You need [Rust](https://www.rust-lang.org/tools/install) on Windows.

```
cargo build --release
```

The program is `target\release\BurnCraft.exe`.

## License

BurnCraft is free to use under the [PolyForm Shield 1.0.0](LICENSE) license: there is no license key, trial or activation. The open-source parts it is built with keep their own licenses; see [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).
