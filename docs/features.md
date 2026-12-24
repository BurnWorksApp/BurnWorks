# Features

Everything BurnWorks can do, grouped by job. Hover over any button in BurnWorks to see what it does; press F1 for its help.

## Safety

- A big red **STOP** on every screen whenever the laser may be on, and **F9** stops it from any program
- After a STOP nothing burns until you clear it; Resume and Start are refused until then
- Power is never sent above 100%, and every job is checked against your design before it is sent
- Nothing burns until BurnWorks has read the laser's own bed size, top speed and 100% power value
- The Start window shows the time a job takes and asks you to confirm the safety checks
- **Before you burn** steps in the Start window: framed the job (ticked by itself after a Frame of this same job, with a reminder when the design changed since), laser focused, layer settings right for the material, exhaust on. Each can be switched off in Device Settings > Job checklist
- Laser-mode check (`$32`), protected safety settings, and Windows kept awake during jobs
- **Job Queue**: designs, projects or G-code files lined up with copies and a note each. The queue never starts a job by itself: Start next opens the normal Start window, and STOP pauses the queue and holds the stopped job
- A job sent while the head is still moving waits for it to stand still instead of being refused
- **Watch from Phone** (off unless you turn it on): progress, time left, layer, the design with the burned part shown, head position and live camera on a phone on the home network, behind a PIN. The page has STOP and Pause only; it cannot start, resume, move or fire the laser
- **Continue after STOP**: carry on a stopped job from a little before where it stopped, with Align to check the material has not moved
- **Skip & Rework pieces**: the job is made piece by piece (an outline and everything inside it); while it burns, click a piece on the design to skip it (it finishes what it is doing, then gets no more passes) or rework it (one more pass after the job, in the same place). Pause after each pass stops the laser between passes so you can check. Lines, fills and pictures; skipping can never leave a burn that is not in the design. The job log counts pieces skipped and time saved (GRBL lasers)
- **Change speed and power while it burns**: the Laser panel shows the running job's speed and power with -10, -1, 100%, +1 and +10 buttons. When the job finishes, BurnWorks offers to save what it really ran at into the layers (Undo takes it back), and the job log notes it. The laser never burns above its own 100% power, and STOP puts everything back
- A built-in **practice laser** for trying everything with no hardware; it speeds up, slows for corners and stops like a real one

## Connecting

- Works with GRBL 1.1 lasers (most hobby diode lasers). grblHAL and FluidNC speak the same language and should work too: please report how it goes
- **Experimental, not yet tested on real hardware:** Ruida CO2 lasers over the network (Laser panel > CO2 laser on the network), and Marlin lasers built with the emergency parser (BurnWorks switches to Marlin commands by itself). Testers wanted: please report how it goes
- **Experimental:** LaserPecker LX1 over USB. Until it has been checked on a real LX1 its laser stays off: moving and framing only. The LP1 to LP4 are not supported (Bluetooth only, or their own command language)
- **Experimental:** K40 (M2 Nano board) over USB, through the chip maker's CH341PAR driver. Until it has been checked on a real K40 its laser stays off: Home, moving and framing only. Practice K40 tries the K40's way of working (bed size, Home first, power set on the machine) at real speed
- **Experimental:** galvo lasers (fiber, UV, CO2 galvo) on LMC boards over USB through the WinUSB driver: lens field, source, frequency, lens correction, speeds and delays, and repeat marking (mark the whole job up to 1000 times in one go, with the time estimate counting every round), and cylinder correction for marking tumblers, pens and bottles without a rotary (the design is wrapped round the object up to 60 degrees each side of its top line, so text keeps its size). Until it has been checked on a real galvo its laser stays off: Frame traces with the red aiming light. Practice galvo tries it without a laser
- **Galvo lens set-up wizard**: lens size (from the label or typical sizes F100 to F420), a test square with one and two ticks marked on scrap, then Mirror and Swap X/Y from where the ticks came out and scale, keystone, rotation and offset from four measured edges; mark again to check
- Controllers BurnWorks cannot control safely (Smoothieware, GRBL older than 1.1, Marlin without the emergency parser) are recognised and nothing is sent to them
- **Laser-off connection test** for Ruida lasers: reads the controller's id, status, head position and bed size, with the beam off and nothing moving, and shows a report you can copy. See [Supported lasers](supported-machines.md) and [Testing BurnWorks on your laser](testing-your-laser.md)
- Find my laser lists the USB devices; Connect picks the only one by itself
- Saved device profiles with their own settings, a default device, export and import
- Machine Settings: read and change the controller's settings. **Laser PWM frequency**: shows the laser's frequency and writes a new one, with the setting number ($33 by default) and its unit (Hz or kHz) changeable for lasers that keep it elsewhere; the old value is kept with a one-click Put back, and the power settings are never touched
- Console for sending your own commands through the safety gate, and macros
- Next-step hints that walk a new user through connecting and a first job

## Drawing and editing

- Lines, rectangles, ellipses, polygons, stars, curves, freehand drawing and text
- **Font previews**: the font list shows every font's name in that font, with Find a font; after choosing one, Up and Down step through the fonts on your text
- **Sketches**: lines, arcs and curves held by rules and measurements
- Edit points, trim, offset, weld and boolean shapes (union, subtract, intersect), close and join paths
- Knife (cut shapes in two along a line) and Eraser (rub part of a shape away)
- Arrays: grid (with Fill the bed), circular, and copies along a path
- Align, distribute, flip, mirror, rotate, group, lock, dock and nest shapes. True Nest keeps clear of keep-out zones drawn on tool layer T1 or T2, and Quick Nest with Padding 0 can cut shared edges once. Align lines shapes up with the whole selection or with the shape clicked last, which stays put (marked in orange); a group moves as one piece. Example: an ornament's hanger centred on its top in two clicks **Align with Dots** (key L, also in the tool column), the way Tinkercad does it: three dots along the top of the selection and three down each side; point at a dot to see where the shapes would go, click it to line them up, and click one of the selected shapes first to line the others up with it.
- **Merge** (Ctrl+M, also in the tool column), like Tinkercad's Group: the selected shapes become one shape, and shapes marked as holes (H, drawn grey) are cut out of it. **Unmerge** (Ctrl+Shift+U, or Ungroup) gives the shapes back, moved and sized as the merged shape has been since.
- Bar codes and QR codes (Code 128, Code 39, EAN, UPC-A, UPC-E, Data Matrix), variable text (serial numbers, dates, CSV)
- Makers: boxes, living hinges, jigsaw puzzles, stencil bridges, spur gears, signs, name keychains, Christmas ornaments (bauble, star, tree, heart), and packaging (tuck-end boxes, trays, and trays with lids)
- **Product templates** (Tools > Makers): round and square coasters, ornaments, pet tags, dog tags, keychain tags, bookmarks, desk name plates, and ready-made slate coasters, tiles, cutting boards and tumbler wraps at their usual sizes. The engraving area and a line of text are ready; a blank's outline goes on a guide layer that is not burned, for lining it up with Frame.
- **Kerf finder** (Tools > Makers): cut one test square, measure the piece (and the hole) with calipers, and the kerf goes on the layer's Kerf Offset or into the Box maker; kerfs are kept per material and thickness.
- Warp and deform, text on a line or round a shape (outside over the top, or inside along the bottom, with a gap you choose), tabs, finger notches
- **Bend Text**: drag the blue dot in a selected text up (rainbow) or down (smile) to curve it around a circle, or type the angle in Bend; double-click the dot to straighten. Distort decides whether the letters curve too; the text stays editable
- Undo history, snapping to the grid and to other shapes
- **Automatic guidelines**: while you drag shapes, their edges and middle jump into line with other shapes and the bed, and a pink line shows what they line up with. Hold Alt to move freely; Edit > Settings turns them off
- **Steady moves**: a slip of the hand as you let go of a dragged shape is undone (Steady release). While dragging, Shift keeps the move straight, Ctrl+Shift moves the shapes a tenth as far as the mouse, Enter locks them where they are, and Esc puts them back; the keys show along the bottom of the design
- **Corner Radius** (Tools): round, inverted round or chamfer the sharp corners of any line, rectangle, polygon or star
- **Blend Curves** (Tools): join two open lines at their nearest ends with a smooth curve that carries on in each line's direction, no kink; choose how far it bulges
- **Smooth Curve** (Tools): take the wobble out of freehand or traced lines while real corners stay sharp and the ends stay put
- **3D Model to Depth Map** (Tools): turn an STL model into a grey picture for 3D relief engraving, seen from any side, at the model's real size; high parts stay white, low parts burn deepest (or invert for a mould)
- **Remove Shared Edges** (Tools): where outlines lie on top of each other, the line is cut once
- **Lock / Unlock** with Ctrl+Alt+L
- Box select by direction: drag right (red box) to pick shapes wholly inside it, drag left (green box) to pick every shape it touches; Shift-click adds, Ctrl-click adds or takes away
- A box can start inside an outline: drag from the empty middle of a panel round some letters to pick the letters, not the panel
- Right-click quick menu for the selection: cut, copy, paste, duplicate, delete, group, lock, convert, preview, trace image, show properties and more
- Up/down arrows beside the position, size and turn boxes for small nudges (Ctrl x10), and the mouse wheel over a number

## Files

- Open and save BurnWorks projects (`.bcraft`), with notes and pages; notes can open with the project and show in the Start window, to be ticked as read before the job starts
- Import SVG, DXF, PDF, Adobe Illustrator (`.ai`), HPGL plot files (`.plt`), STL footprints and pictures (PNG, JPG, BMP, GIF, TIF, WebP, HEIC)
- Open or import project files saved as `.lbrn` or `.lbrn2`: shapes, curves, groups, pictures and outlined text, with each layer's mode, speed, power, passes, interval and dithering (power is never set above 100%). A layer that fills and then outlines comes in as one layer with an outline sub-layer, or as two layers with each shape grouped with its copy: asked the first time, or set in Edit > Settings > Import
- Bring a G-code file in as shapes you can edit (one layer per power level)
- Export SVG, DXF, PDF (true size, vector) and PNG (your choice of DPI, white or see-through) and G-code; print your design (Print Black Only or Keep Colors), with your own print line width and Actual size or Fit to page
- A Check-up after importing finds wrong sizes, open shapes and other problems, with a fix for each
- Bundles: a design with its materials and macros in one file
- Build plate tabs: several projects open at once, so you can set up the next one while another burns
- The saved projects you had open come back in their tabs the next time BurnWorks starts (Settings > Projects turns this off)
- Auto-saved copies, one for every build plate

## Layers and cut settings

- A colour per layer, each with its own mode, speed, power and passes
- Change speed and power right in the Cuts / Layers list, with arrows; click a layer to select all its shapes; right-click a layer to hide, switch off, select or flash it
- Each layer colour keeps its last settings for your next design, even after a restart (or loads your defaults every time, if you prefer)
- Modes: Line (cut or score), Fill (engrave), Outline fill, Picture
- Fill interval, angle, cross-hatch, overscan, flood fill and bi-directional fill
- Overscanning, worked out from the speed and how fast your laser speeds up, or your own distance
- Kerf offset, perforation, tabs, overcut, lead-in and lead-out
- Sub-layers, per-shape order and power, Z offset and Z step per pass
- Tool layers for guides and notes that never burn

## Pictures

- 16 picture modes (dithering), with brightness, contrast and gamma: Threshold, Ordered 8x8 and 4x4, Blue noise, Atkinson, Dither (Floyd-Steinberg), Stucki, Jarvis, Sierra, Sierra Lite, Burkes, Newsprint, Halftone, Sketch, Grayscale and 3D slice
- **Photo Lab** (Tools): one-click presets for 12 materials, or your own list of 35 steps (local contrast, curves, levels, dehaze, film black and white, channel mixer, unsharp mask, clarity, blurs, edges, threshold, pencil sketch, shape masks, upscale and more), seen before, after, or as it will burn at the layer's line interval; save and load workflows, and apply to many pictures at once
- **Photo Lab AI**, through the AI chat's service (Claude, OpenAI-style, Ollama vision models or Claude Code): **Remove background** (the AI traces the subject and BurnWorks snaps the edge to the photo) and **Ask the AI for steps** for the photo and material
- **3D slice relief**: one pass per depth step (up to 255 depths), then cleaning passes at a lower power to clear soot and char from the bottom of the carving
- Minimum and maximum power, threshold, negative, scan angle and dot width
- Trace a picture into shapes with a live yellow preview: by shade (threshold, high pass, low pass and scale sliders) or by colour (click a colour, set the tolerance); a box to trace only part of the picture; and Trace, Trace outer edge, or Trace and detach (cuts the picture to the traced part)
- Select part of a picture with the Magic Wand (it picks by the shades you see, after Adjust Image), Lasso, Polygon Lasso or Magnet Lasso (snaps to edges), then erase it, keep only it, or turn it into a smooth cut line
- The Trace window resizes both ways; its picture grows with it, zooms with the mouse wheel or the + and − buttons, and scrolls when zoomed in
- **Trace box on the design**: with the Trace window open, drag over the picture on the design to choose the part to trace
- **Measure** by dragging or clicking two points; a measure started on a picture stays on it and resizes with it; **Scale picture to match** sizes a picture from a real length
- **Your own button order**: Window > Rearrange buttons, then drag the buttons of the top toolbar (and its dividing lines) and the tool column into the order you like; it is saved, and Reset button order puts the usual order back
- **Box Select** for pictures: drag a box, then Keep Only Selected Area trims the picture to it
- **Pictures list** in Cuts / Layers when two or more pictures are on the bed: a small picture and the name of each (double-click a name to type your own), Show (hidden pictures are not burned), select, move Up or Down the stack, Lock, and **See-through** (fade a picture on screen to draw or trace over it; the burn is unchanged)
- Crop and mask pictures

## Running jobs

- Preview every move in order, with the time it will take; photos show their real shades
- Pictures show on the design as smooth shades; View > Pictures as Burn Dots shows the dots the laser will burn
- The pointer changes over the size handles (arrows) and the turn dot (a hand)
- Made for big work: traces with a million points and photos of 24 megapixels and more stay quick to draw, preview and start
- Frame with the laser off, or at very low power, once or continuously, at a speed you set
- Start from absolute position, the head's current position or a saved origin
- **Set Home Here**: when the head is already in the home corner but shows somewhere else on screen, one button makes that spot 0, 0 without moving anything (it asks first, and can be undone)
- Optimisation: inner shapes first, shorter travel
- Material test, interval test and focus test grids, and a Material Library of settings that worked
- Material Analyzer: a finished material test opens as a grid. Say what each square did (cut out or not, edge, burn depth, kerf) and BurnWorks finds the best settings, saves them as your own and works out other thicknesses
- Over 300 starting settings for about 100 materials on a 10 W diode laser, from the makers' own tables, each with its source: cutting, engraving, lines and photos
- Time estimates worked out from your laser's own top speed, acceleration and corner settings, and corrected by how long your finished jobs really took
- Rotary (chuck or roller) with test roll, motorised Z, taper warp for cups. Rotary Setup's **Work it out for me** calculator takes the motor's steps, microstepping and gearing and either sets Travel per rotation (nothing written into the laser) or writes the steps per mm into the laser ($101 or $103), keeping the old value with a one-click Put back for flat burning
- Camera overlay and Print and Cut with two printed marks
- **Camera lens calibration**: add a grid of dots to the design, burn it on scrap, take a photo, and BurnWorks finds the lens correction that makes the rows straight
- Network cameras: a snapshot or MJPEG address (with user name and password if needed) works as a live camera, just like a USB camera
- A tune played by the laser's motors when a job finishes (optional)

## Tool trays and foam inserts

- **Outline objects from a photo**: photograph your tools and get true-size outlines with clearance; the outlines update as you move the sliders
- Size from printed marks, a coin, four corners, two points, or the insert you already cut
- Finger notches
- Split onto Plates: a design or photo bigger than the bed (or your sheets) is cut into pieces that each fit, with puzzle, dovetail or straight joints. Flat pins cut from scrap (bow-tie or straight) drop into slots across the cut to line the pieces up side by side; or use dowel holes with joining strips, ticks and plate numbers. BurnWorks places the pins, or you do (Tools > Add Joining Pin: click, drag or remove them on the cut lines; both pieces always match). A design too big for the bed shows faint lines where it will be split while you draw
- An Art Library for your saved shapes

## AI agents (optional)
- **AI chat bar**: ask in plain words ("add a 50 mm circle in the middle") and the AI changes the design. Docks to any edge; its arrow opens the conversation; the first click opens the set-up: Claude with your own key, any OpenAI-style service, a model on your PC with Ollama, or your own Claude Code session. It can size, turn, copy and line up shapes, join them or cut one out of another, outline them, write and bend text, run text round a circle, trace a picture, and save or export a file when you ask. Design tools only, every change can be undone, and it can never start, frame or fire the laser
- **Attach files in the Claude Code chat**: the + button beside the chat box, or drop files on the chat bar (drop them anywhere else and they go on the design, as always). Up to 6 files a message; Claude sees pictures, reads drawings such as SVG and G-code, and can import any of them into the design

- **Claude Code in the AI chat**: your own Claude Code session answers what you type in BurnWorks, with no key and no session id. Open Claude Code starts one that can only use BurnWorks's design tools, or connect a session you already have. New to Claude Code? Walk me through checks the PC, installs Claude Code with its official installer, opens it for you to sign in and ticks each step off by itself
- Off unless you turn it on (Edit > Settings > AI agents). An AI agent on your PC that speaks MCP, such as Claude Code, can look at the design, add, change, combine and line up shapes and text, trace pictures, set layer speed and power, import and export files and save the project
- An agent can never start, frame or fire the laser, or move the head: you press Start. Every change can be undone, and the AI agents window lists what agents did
- Agents that start their servers as programs can run BurnWorks.exe --mcp-stdio, so the secret key stays out of their settings; Help > Connect an AI agent opens the setup

## Your layout

- **Beginner Mode**: only for those who choose it. Every install starts in Full Mode with every feature; turn on Beginner Mode in Window > Beginner Mode. It shows only the everyday tools (drawing, text, pictures, makers and product templates, lining up, the material and focus tests, and burning) and hides the advanced menus, toolbars and panels; STOP, Start and Frame always show, and the search box and shortcuts still reach everything. **Switch to Full Mode** at the top right gives every tool back in one click, and Window > Beginner Mode switches either way. In Beginner Mode, Window still lists the panels it shows, so a closed Cuts / Layers or Laser panel can always be opened again. Closed panels are easy to bring back: the Window menu lists every side panel at the top, and while the layers list (Cuts / Layers: each colour's speed and power) is closed, the Laser panel shows a **Show Layers (speed and power)** button

- Panels and toolbars you can move to any edge, layout presets, light and dark themes
- Your own keyboard shortcuts
- Millimetres or inches
- **Everything is remembered**: the window's size and place, open panels and toolbars, panel width, button order, layer speed and power and all settings come back as you left them. Help > Reset to Default puts it all back to the usual set-up (it asks first, and keeps your designs and libraries)
- Right-click the design with any tool for the quick menu: Cut, Copy, Group, Trace Image and more
- **Search box** right after the Help menu (Ctrl+F): type a word to find any command, panel or setting. It knows the words other programs and plain English use (vectorize, weld, workspace, dark mode...), finishes words as you type, offers "Did you mean" for typos, ranks the best match first, and each result's hover says where it lives; a click or Enter uses it, and a click on the design closes the results
- **Every command explained**: hover over any menu command for a short description, and the [command reference](commands/README.md) lists every command by menu, with where it is and its shortcut
- **Every window fits the screen**: windows too tall get a scroll bar, and BurnWorks opens maximised the first time and after Reset to Default
- **Report a problem or ask for a feature** from the Help menu: it opens the BurnWorks Issues page on GitHub
- **Release notes** in the app: they show once after each update, and any time from Help > Release Notes, newest first
- Your own bed size in Settings, when the laser does not report it
- **Line angle and length while drawing**: the line tool shows the next line's angle (0 up, 90 right, 180 down, 270 left; Shift for 5 degree steps, Ctrl for 10) and its length beside the middle of the line; each can be turned off in Settings
- **Shape measurements while drawing**: rectangles and ellipses show their width and height beside their sides, circles their diameter (Ø) and radius (r), polygons their side and radius, stars their outer and inner radius; on by default, off in Settings
- **Eraser** rubs out part of closed shapes and of plain lines (lines are split where you erase)
- **Bed size button** in the Laser panel: shows the bed size in use and opens Settings to set your own
- **Circle tool** drawn from the middle, Shift for perfect circles and squares, and centres that snap to other shapes' centres (a circle drops right round a traced drawing)
- Rotate handle that snaps to 45 and 90 degrees (Shift: 15 degree steps, Alt: freehand)
- Paste a screenshot or any copied picture straight onto the design with Ctrl+V
- **Languages**: the Language menu (also Help > Language) shows BurnWorks in English, Čeština (Czech), Español (Spanish) or Русский (Russian), plus a just-for-fun Canadian, eh? version (Sorry instead of Cancel; safety words stay plain). Menus, buttons, tooltips, windows and messages are translated, and the choice is remembered. Language packs add any other language from a standard .po file: Export for Translating saves every word for a translation program such as Poedit, Load a Language Pack adds the finished file (it can also correct a built-in language), and Get More Languages opens the shared packs on GitHub. Chinese, Japanese, Korean and Hindi packs use fonts that come with Windows. Request a Language opens a request on GitHub

