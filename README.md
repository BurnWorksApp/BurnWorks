# BurnWorks

A free laser design and control program for Windows, for GRBL diode lasers.

Draw or import a design, set power and speed per layer, frame it, and burn it, all in one program.

If you have used other laser software, BurnWorks will feel familiar: layers, cuts, fills, framing and Start work the way you expect. It also brings together features you would otherwise find spread across several separate programs: design, picture tracing, nesting, box and puzzle makers, camera placement, material testing and job queues. Every part is custom coded, and the full source code is here on GitHub.

## ⬇️ [Download BurnWorks for Windows](https://github.com/BurnWorksApp/BurnWorks/releases/latest/download/BurnWorks-Setup.exe)

**No programming needed.** Click the link above, open the file when it has downloaded, and follow the steps. ([How to install](#download-and-install) · [all versions](../../releases))

> **BurnWorks is in beta.** It has been tested on the practice laser built into it and on real GRBL 1.1 diode lasers, but not on every laser. Try every new job at low power on scrap first.

## Safety first

A laser can start fires and blind you in an instant. BurnWorks adds checks, but it cannot replace you.

- **Never leave a running laser.** Stay with it from Start until it is finished and cool.
- **Wear laser glasses** made for your laser's wavelength, and keep others away.
- **Keep the laser's own power switch or emergency stop within reach.** BurnWorks's STOP (the red button on every screen, or **F9** from any program) stops the job, but no program can stop a laser it can no longer talk to, for example if the USB cable comes out.
- **Have a fire extinguisher nearby** and never burn PVC, vinyl or other chlorine plastics.
- Power is never sent above 100%, and every job is checked before it is sent, but check your settings before every job.

Read the full [safety page](docs/safety.md) before your first job.

## Download and install

You do not need to build or compile anything. Ignore the green **Code** button at the top of this page: it downloads the source code, not the program.

1. **[Download BurnWorks-Setup.exe](https://github.com/BurnWorksApp/BurnWorks/releases/latest/download/BurnWorks-Setup.exe)** (about 8 MB). This link always gets the newest version.
2. Open the downloaded file (it is in your **Downloads** folder, or click it at the top or bottom of your browser).
3. Windows may say **"Windows protected your PC"** because BurnWorks is not signed with a paid certificate. Click **More info**, then **Run anyway**. Your browser may also ask whether to keep the file: choose **Keep**.
4. Setup asks which shortcuts you want and opens BurnWorks when it finishes. You will find it in the Start menu as **BurnWorks**.

To update later, use **Help > Update BurnWorks** inside the program, or download and run Setup again: your settings are kept.

Works on Windows 10 and 11 (64-bit).

To try BurnWorks without a laser, press **Connect to PRACTICE laser** in the Laser panel. It runs jobs at real speed and shows the head moving, but sends nothing to any hardware.

## User guide

Start with the [user guide](docs/README.md): safety, installing, a first job step by step, every feature, tool trays from a photo, and troubleshooting.

## What it does

- **Multi-language:** English, Čeština, Español and Русский (plus a just-for-fun Canadian, eh?). Anyone can add a language with a standard .po translation file (Language > Language Packs)
- **AI built in (optional):** describe what you want in the AI chat and it draws it on your canvas. Use Claude Code on your normal plan, your own API key, or a free local model; never required, and AI can never start the laser
- **Change speed and power while it burns**, then save what the job really ran at into your layers
- **Material Analyzer:** score material test squares, keep the best settings, with a starting table for 10 W diodes
- Drawing tools (including freehand), text, sketches with measurements, offsets, arrays, boolean shapes, knife and eraser, nesting
- Import SVG, DXF, PDF, AI, HPGL, pictures and STL footprints, and bring G-code in as editable shapes
- Open project files saved as `.lbrn` or `.lbrn2`, with their layers and settings
- Trace pictures by shade or by colour with live sliders and a yellow preview; trace only the part you box
- Magic Wand, Lasso and Magnet Lasso for pictures: erase a background, keep a part, or make a cut line
- Makers for boxes, hinges, puzzles, gears, signs and packaging; bar codes, QR and Data Matrix codes
- Line, fill, outline fill and picture layers, each with its own power, speed and passes, edited right in the layer list and remembered for next time
- Box select by drag direction, a right-click quick menu, layer right-click menus, and arrows (or the mouse wheel) beside the number boxes for small nudges
- Material test, focus test and interval test grids
- Framing (laser off, or at very low power), with continuous framing
- Continue a stopped job from where it stopped
- Watch a job from your phone on the home Wi-Fi, with STOP (the phone cannot start the laser)
- A job queue with copies and a note per job; it never starts a job by itself
- Rotary, camera alignment (USB or network camera), print and cut
- Outline objects from a photo of your tools for foam and drawer inserts, with outlines that follow the sliders
- Export SVG, DXF, PDF and PNG
- Movable panels and toolbars, light and dark themes
- Optional: let an AI agent such as Claude Code work on your design over MCP (it can never start the laser)

See the full [features list](docs/features.md). The built-in guide (Help > Getting Started) explains each part.

## Versions

Every version is a [release](../../releases) with its installer, and [CHANGELOG.md](CHANGELOG.md) says what changed in each one. In BurnWorks, Help > Update BurnWorks checks for a newer version and installs it.

## Getting help

- **Questions:** [Discussions](../../discussions)
- **Something wrong?** [Report a problem](../../issues/new?template=problem.yml). In BurnWorks, Help > Troubleshooting > Make a Support File saves your settings and the laser messages in one file you can attach.
- **Ideas:** [Request a feature](../../issues/new?template=feature_request.yml)

The same links are in BurnWorks's Help menu.

## Building from source

You need [Rust](https://www.rust-lang.org/tools/install) on Windows.

```
cargo build --release
```

The program is `target\release\BurnWorks.exe`.

## License

BurnWorks is free to use under the [PolyForm Shield 1.0.0](LICENSE) license. The open-source parts it is built with keep their own licenses; see [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).
