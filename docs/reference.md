# Reference

Every part of BurnWorks, in the order of Help > Documentation in the program. For every single menu command, see the [command reference](commands/README.md).

- [Safety first](#safety-first)
- [Getting started](#getting-started)
- [Layers](#layers)
- [Drawing and editing](#drawing-and-editing)
- [Text](#text)
- [Pictures](#pictures)
- [Job tools](#job-tools)
- [Camera and Print and Cut](#camera-and-print-and-cut)
- [Rotary and Z](#rotary-and-z)
- [Files](#files)

## Safety first

BurnWorks never asks for more than 100% power, checks every job against your design before sending it, and shows a big STOP button whenever the laser runs. F9 always stops. A software STOP cannot help if the USB link or controller fails: keep the laser's own power switch or emergency stop in reach, wear the right glasses and never leave a job running alone.

## Getting started

Help > Getting Started walks through a first job step by step, and Show me points at each button on the screen. In short: connect the laser (Laser panel), draw or import, pick a colour (layer) at the bottom and set its speed and power in Cuts / Layers, then Preview, Frame and Start.

## Layers

Each colour is a layer with its own mode (Line, Fill, Outline fill, Picture), speed, power, passes and more. Layers burn in the order shown. T1 and T2 are tool layers for guides; they never burn. Untick Output to skip a layer, untick Show to hide it on screen.

## Drawing and editing

Left toolbar: Select, Draw Lines, shapes, Edit Nodes, Trim, Add Tabs, Text, Position Laser, Measure, Offset, Weld/Boolean, Arrays. Arrange menu and toolbar: group, flip, rotate, align, distribute, dock, move to the bed or the laser. Every change can be undone (Edit > Undo History).

## Text

Edit Text (Ctrl+T): click to place text and type. The Text Options toolbar sets font, height, spacing, alignment, bold, italic, upper case, distort and welded. Variable Text fills in {serial}, {date}, {time} and {csv1}... from the Variable Text panel.

## Pictures

Import a photo, put it on a Picture layer and choose a picture mode (Jarvis is a good start). Adjust Image and Trace Image are in the Tools menu. Crop, mask and replace are there too.

## Job tools

Preview shows the job move by move with a time estimate. The Start window shows the estimated time and when it will be done; while a job runs, the status bar, the window title and the box under STOP show how far it is, the time left and the finish time (pauses are not counted). After each finished job on the real laser, BurnWorks learns how long jobs really take and corrects future estimates. Material Test burns a grid of squares straight from its own window (presets for cutting and engraving, with Preview, Frame, Start and Save G-code there); Interval Test does the same for line spacing (fill interval); Focus Test makes a test design. The Material Library keeps settings that worked. Macros send your own commands through the safety gate.

## Camera and Print and Cut

Cameras / Overlays: import a photo of the bed, click four known points, and it appears under your design. Print and Cut lines a job up with two printed target marks.

## Rotary and Z

Rotary Setup (Laser Tools) for chuck or roller rotaries, with Test Roll. Device Settings switches on a motorised Z; each layer can then have its own Z height. Taper Warp is for cups that narrow.

## Files

Projects are .bcraft files (design, layers, pages, notes). Import SVG, DXF and pictures; export SVG, DXF and G-code. Bundles carry a design with its materials and macros.
