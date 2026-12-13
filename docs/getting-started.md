# Getting started

The same chapters as Help > Getting Started in BurnCraft. In the program, "Show me" points at each button on the screen.

- [1. Safety first](#1-safety-first)
- [2. Try it with the practice laser](#2-try-it-with-the-practice-laser)
- [3. Connect your laser](#3-connect-your-laser)
- [4. A tour of the window](#4-a-tour-of-the-window)
- [5. Draw or import a design](#5-draw-or-import-a-design)
- [6. Moving around](#6-moving-around)
- [7. Select, move and size](#7-select-move-and-size)
- [8. Colours and layers](#8-colours-and-layers)
- [9. Cut settings](#9-cut-settings)
- [10. Preview](#10-preview)
- [11. Where the job burns](#11-where-the-job-burns)
- [12. Frame](#12-frame)
- [13. Start, pause and STOP](#13-start-pause-and-stop)
- [14. Your first material test](#14-your-first-material-test)
- [15. First project: a name tag](#15-first-project-a-name-tag)

## 1 Safety first

Before every job:  
- Wear laser glasses made for your laser's light.  
- Keep the laser's own power switch or emergency stop within reach.  
- Never leave a job running alone, and keep a fire extinguisher near.

BurnCraft helps too:  
- It never sends more than 100% power.  
- It checks every job against your design before sending it.  
- A big red STOP button shows on every screen while the laser runs. F9 always stops; Esc stops while the laser runs.

A software STOP cannot help if the USB cable or the laser's controller fails. That is what the power switch is for.

## 2 Try it with the practice laser

BurnCraft has a pretend laser built in. Everything works with it, but nothing is sent to any hardware, so it is the safe way to learn.

1. In the Laser panel (lower right), press Connect to PRACTICE laser.  
2. The status bar at the bottom says PRACTICE LASER.  
3. Try every chapter here with it. Disconnect when you are done.

## 3 Connect your laser

1. Plug in the USB cable and switch the laser on.  
2. In the Laser panel (lower right), press Connect to real laser. With only one USB device, BurnCraft finds it by itself; with more, choose the laser's port in the list next to Devices first (a laser usually shows as CH340 or CP210x).  
3. Or open Laser Tools > Manage Devices and press Use and connect next to your laser, or Connect next to its port under Find my laser.  
4. The Laser panel says Ready. BurnCraft reads the bed size, top speed and the 100% power value from the laser itself; nothing burns until it has them.  
5. Press Home: the head goes to its home corner.

New to BurnCraft? The orange next-step hints point at what to press. Help > Show Next-Step Hints turns them on or off.

## 4 A tour of the window

Press Show me to label each part on the screen.

A  Menus: every command.  
B  Main toolbar: files, undo, zoom, Preview, settings, and arranging shapes.  
C  Numbers bar: position and size of what is selected.  
D  Tools: draw, edit and shape tools.  
E  Design area: the laser's bed, with rulers in mm.  
F  Panels: Cuts / Layers, Move, Console and more above; Laser below.  
G  Colours: one per layer.  
H  Status bar: mouse position, laser state, job progress.

Hover over any button to see what it does. Window > Reset to Default Layout puts everything back.

## 5 Draw or import a design

Draw with the tools on the left:  
- Draw Shape: rectangle, ellipse, polygon, star. Drag on the design. The tool stays on so you can draw more; press Esc (or the arrow tool) to go back to Select.  
- Draw Lines: click each point; click the first point again, or press Enter, to finish.  
- Text (Ctrl+T): click where it goes and type.

Or bring something in: File > Import (Ctrl+I) reads SVG, DXF, STL and pictures (PNG, JPG, BMP, GIF, TIF, WebP, HEIC). You can also drag files onto the window.

Ctrl+Z undoes anything.

## 6 Moving around

• Mouse wheel: zoom in and out where the pointer is.  
- Drag with the middle or right mouse button: move the view.  
- Zoom to Page (toolbar) shows the whole bed again.  
- The rulers along the top and left are in mm, from the bed's 0 to its far edge.

Edit > Settings has the grid size, ruler spacing, snapping to the grid and the cursor guide lines.

## 7 Select, move and size

• Click a shape to select it; Shift-click adds more. Drag a box round shapes to select them all.  
- Drag a selected shape to move it. The arrow keys nudge it.  
- Drag the square handles to size it, and the round handle to turn it.  
- For exact numbers, type in the Numbers bar: XPos, YPos, Width, Height and Rotate. The padlock keeps the width and height in step.

The Arrange toolbar lines shapes up, flips and groups them.

## 8 Colours and layers

Each colour is a layer, and each layer has its own settings, so one design can cut, score and engrave.

1. Select shapes, then click a colour at the bottom: they move to that layer. New shapes go on the colour you picked last.  
2. Cuts / Layers (upper right) lists the layers in use, in the order they burn.  
3. Untick Output to skip a layer; untick Show to hide it on screen.

T1 and T2 are tool layers for guides and notes. They never burn.

## 9 Cut settings

Double-click a layer in Cuts / Layers (or press Edit) to set how it burns.

Mode:  
- Line: follows the lines. For cutting and scoring.  
- Fill: burns the inside of closed shapes, line by line. For engraving.  
- Outline fill: fills with rings that follow the shape.  
- Picture: for photos and pictures.

Speed is in mm per minute, power in % (never above 100%), and Passes repeats it.

Not sure what to use? Make a material test (next chapters) and keep what works in the Material Library.

## 10 Preview

Preview (toolbar) shows the job exactly as it will be sent: every move in order, with a slider and Play.

Red lines are travel with the laser off. The window also shows how long the job will take and how far the laser burns.

Optimization Settings (Laser panel) can cut inner shapes first and shorten the travel.

## 11 Where the job burns

Start From, in the Laser panel, says where on the bed the job goes:  
- Absolute Coords: where it is in the design area. What you see is where it burns.  
- Current Position: from where the head is now. The nine Job Origin dots say which point of the design sits under the head.  
- User Origin: from a spot you saved.

Use Selection Origin places the job by the selected shapes only.

## 12 Frame

Frame moves the head round the outside of the job with the laser off, so you can check the material is in the right place and big enough.

Frame (rubber band) follows a tight outline round the shapes instead of a box.

If the frame would leave the bed, BurnCraft says so and sends nothing.

## 13 Start, pause and STOP

1. Press Start (Laser panel). BurnCraft makes the job and checks it against your design.  
2. The Start window shows the time it will take. Tick the safety checks, then START BURNING.  
3. While it runs, the status bar, the window title and the box under STOP show how far it is and the time left.

Pause holds the job; Resume carries on.  
STOP (the big red button, or F9) stops at once. Afterwards press Clear the stop in the Laser panel, once the laser is safe.

## 14 Your first material test

Every material burns differently. A material test burns a grid of small squares, each with its own power and speed, so you can see what works.

1. Laser Tools > Material Test (or press Open it).  
2. Pick a preset: Diode - Cut test (slow, outlines) or Diode - Engrave test (fast, filled). Change the ranges if you like.  
3. Put a scrap of the same material on the bed, press Frame to check where it lands, then Start.  
4. Pick the square you like. The labels give its speed (rows) and power (columns).  
5. Save them in the Material Library (lower right), so next time you just pick the material.

## 15 First project: a name tag

Try this with the practice laser first.

1. Click colour 00 at the bottom. Choose Draw Shape > Rectangle and drag a box.  
2. In the Numbers bar, set Width 80 and Height 30.  
3. Click colour 01. Choose Text, click inside the box and type your name.  
4. Select both (Ctrl+A), then Align Centers on the Arrange toolbar.  
5. In Cuts / Layers, set layer 00 to Line (it cuts the tag out) and layer 01 to Fill (it engraves the name). Use the settings from your material test.  
6. Preview to check, put the material on the bed, Frame, then Start.

Save it with File > Save (Ctrl+S).

## Tips

- Hover over any button to see what it does. If it is greyed out, the hover says why and what to do.
- F1 over a button opens the help for it.
- Press F9 at any time to stop the laser.
- Connect to the PRACTICE laser to try anything safely. Nothing is sent to any hardware.
- Preview shows the job move by move, with the time it will take, before anything is burned.
- Frame first: the head goes round the job with the laser off, so you can check the material is in place.
- Each colour at the bottom is a layer with its own speed and power. One design can cut and engrave.
- Double-click a layer in Cuts / Layers to change how it burns.
- Drag with the middle or right mouse button to move the view; the mouse wheel zooms.
- Ctrl+Z undoes anything. Edit > Undo History goes back several steps at once.
- Make a material test on a scrap before a new material, and save what works in the Material Library.
- Drag files from Explorer onto the window to open or import them.
- T1 and T2 are tool layers: guides and notes you can see but that never burn.
- Edit > Settings sets the grid, ruler spacing, snapping and the cursor guide lines.
- Untick Output on a layer to leave it out of the job without deleting it.
- Window > Reset to Default Layout puts every toolbar and panel back where it started.
