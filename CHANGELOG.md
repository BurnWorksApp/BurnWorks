# BurnWorks versions

BurnWorks was called BurnCraft before 0.23.0, so older entries use that name.

Version numbers are MAJOR.MINOR.PATCH:

- **PATCH** (0.9.0 → 0.9.1): fixes only; nothing new to learn.
- **MINOR** (0.9.x → 0.10.0): new features or changed defaults.
- **MAJOR**: 1.0.0 is the first Release, after the real-laser tests. After that, a MAJOR step means project files or settings from older versions need converting.

Stages: builds up to 0.12.4 are **alpha**; 0.x builds from 0.12.5 on are **beta**, while testing goes on; 1.0.0 is the first **release**. The installer's name says the stage: `BurnCraft-Setup-<version>-alpha.exe`, `BurnCraft-Setup-<version>-beta.exe`, and plain `BurnCraft-Setup-<version>.exe` for releases.

Every installer handed out has its own number. The number is set in `Cargo.toml` and shown in the title bar, Help > About, Generate Support Data, the program's file properties and Windows' Installed apps. The installer script refuses to build a version that already exists or has no entry here.

When you report a problem, say which version you were using (title bar or Help > About).

## 0.93.0 (2026-12-24) - beta

Galvo lens set-up wizard

- Laser panel > Galvo laser > Lens set-up wizard: four steps from a new galvo laser to a lens that marks the right size, the right way round.
- 1. Lens: the field size from the lens label, or a typical size for its focal length (F100 to F420), and the source.
- 2. Test square: added to the design in the middle of the field, with one tick on its top edge and two on its right edge, so it can be told apart however the lens turns or mirrors it. You mark it on scrap yourself, or, on a galvo, trace it with the red aiming light (the laser stays off): enough to see which way round it is.
- 3. Which way round: say where the ticks came out; Mirror X, Mirror Y and Swap X/Y are worked out and applied in one click.
- 4. Measure: the four edges (and, if wanted, how far it is turned and how far its middle is off). Scale, keystone, rotation and offset are worked out; mark again to check, each round gets closer.

## 0.92.0 (2026-12-24) - beta

Skip & Rework pieces

- An idea from a BurnWorks user: Laser panel > Skip & Rework pieces. The job is made piece by piece (an outline and everything inside it, on any layer), and every pass still burns all the pieces before the next pass starts.
- While it burns, each piece shows its number and passes on the design. Click a piece (or use the Pieces list in the Laser panel): Skip (it finishes what it is doing, then gets no more passes: for a piece that already cut through) or Rework after the job (one more pass: for a piece that did not, say where the wood is higher).
- After the job, Rework now burns a piece once more in the same place (only if the material has not moved); it waits in the Start window like any burn.
- Pause after each pass: the laser stops between passes with the laser off, so you can check the pieces, then press Continue.
- Lines, fills and pictures can all be skipped. Each piece's part of every pass starts with a laser-off travel, so skipping can never leave a burn that is not in your design; the job checker approves the whole job as always, and Continue after STOP leaves skipped pieces out too.
- The job log says how many pieces, which were skipped or reworked, and about how much time skipping saved.
- GRBL lasers (and the practice laser): lasers that are sent the whole job at once (Ruida, galvo, K40) cannot skip once a job starts.

## 0.91.0 (2026-12-23) - beta

Galvo cylinder correction

- Galvo lasers: Cylinder (round objects, no rotary), in Laser panel > More laser types > Galvo laser. Mark a tumbler, pen or bottle lying in the field: the design is wrapped round it, so text keeps its size instead of being squeezed towards the sides. Type the diameter, whether it lies along X or Y, and where its top line is (0: the middle of the field).
- Marks may reach 60 degrees round the surface each side of the top line; further out the job is refused, saying how far you may go. Long marks across the cylinder are cut into 1 mm pieces that follow the curve, and Frame traces the wrapped outline.
- The settings show how far the surface drops below the top line at 10 and 20 mm from it, to compare with your lens's depth of focus.

## 0.90.1 (2026-12-23) - beta

Layers easy to bring back

- A user report: the layers list (each colour's speed and power, the Cuts / Layers panel at the top right) had been closed, and the way back was at the bottom of a long Window menu. Now, while it is closed, the Laser panel says so and has a Show Layers (speed and power) button.
- Window menu: the side panels are listed at the top, under Side Panels, so any closed panel is found at once.

## 0.90.0 (2026-12-23) - beta

Galvo repeat marking

- Galvo lasers: Repeat marking, in Laser panel > More laser types > Galvo laser. It marks the whole job up to 1000 times in one go, for deeper marks, without making the job again. Each round starts with a jump back to where the job began, and the settings are sent once.
- The time estimate and the time left count every round.
- Settings saved before this version mark once.
- Translated into Czech, Spanish and Russian.

## 0.89.0 (2026-12-23) - beta

Full Mode for everyone

- New installs now start in Full Mode, with every tool, menu and panel. The first-start question (Beginner Mode or Full Mode) is gone.
- Beginner Mode is still there for anyone who wants it: Window > Beginner Mode, or search for "beginner". Getting Started > A tour of the window mentions it.
- Anyone already in Beginner Mode stays there until they press Switch to Full Mode.
- Translated into Czech, Spanish and Russian.

## 0.88.1 (2026-12-23) - beta

Beginner Mode panel fix

- Fixed: in Beginner Mode, a closed Cuts / Layers panel (speed and power) or Laser panel could not be opened again, because the Window menu hid the list of panels. Window and the right-click Windows menu now list the panels Beginner Mode shows. Ticking one opens it and brings it to the front.
- When F12 has hidden the side panels, both lists also offer Show Side Panels (F12).
- Translated into Czech, Spanish and Russian.

## 0.88.0 (2026-12-23) - beta

Laser-off connection test and supported lasers

- Ruida lasers: Test the connection (laser stays off), in Laser panel > CO2 laser on the network. It asks the controller who it is, its status, where the head is and how big the bed is, and only reads: the beam stays off and nothing moves. It tries both scramble keys (0x88 and 0x11) and says which one the laser understood, and whether it refused the check sum.
- Every message now has a Copy text button, to paste it into a report or a question.
- New guide pages on GitHub: Supported lasers (what works and how far each laser is tested) and Testing BurnWorks on your laser (a safe step-by-step for testers).
- Translated into Czech, Spanish and Russian.

## 0.87.0 (2026-12-23) - beta

Command reference

- Every menu command now has a short description: hover over it to read it, press F1 for more. 131 commands that had none before got one.
- Command reference pages (docs/commands on GitHub): one page per menu listing every command, where it is, its shortcut and what it does. The pages are made from the program itself, so they always match it.
- Translated into Czech, Spanish and Russian.

## 0.86.0 (2026-12-23) - beta

Camera lens calibration

- Camera lens calibration (Cameras panel > Align): Add the lens grid to the design puts a 9 x 7 grid of dots on the bed; burn it on scrap, take a photo, and Find lens correction from this photo sets the lens correction so the rows of dots are straight (it says how far off they were before and after).
- Font list: every font now shows at the same size, with its plain name in grey beside the preview (so symbol fonts can be read).
- Translated into Czech, Spanish and Russian.

## 0.85.0 (2026-12-23) - beta

Curve tools and 3D model to depth map

- Blend Curves (Tools): joins two open lines at their nearest ends with a smooth curve that carries on in each line's direction, so there is no kink. Bulge sets how far it swings; join into one line or add the curve on its own.
- Smooth Curve (Tools): takes the wobble out of freehand drawing and traced pictures. Real corners stay sharp, open lines keep their ends, and closed shapes such as circles stay the same size.
- 3D Model to Depth Map (Tools): turns an STL model into a grey picture for 3D relief engraving, seen from any of six sides, at the model's real size. High parts stay white and low parts burn deepest; Invert makes a mould. Choose the detail in mm per pixel and see a preview first.
- Font list (GitHub issue 6): every font's name is shown in that font. After choosing a font, the Up and Down arrow keys step through the fonts so you can watch your text change (they no longer move the selected shape until you click elsewhere).
- Fixed (issue 7): clicking in Find a font closed the font list.
- Fixed (issue 8): joined-up script fonts such as Segoe Script did not bend with Bend; wide joined letters now curve along the circle.
- All are translated into Czech, Spanish and Russian; the curve tools are one Undo step each.

## 0.84.0 (2026-12-23) - beta

Before you burn: job steps

- Before you burn: the Start window now asks about the steps people forget, not only safety: the job was framed, the laser is focused for this material, the layer settings are right for this material, and the exhaust or fan is on.
- A Frame of this same job ticks "framed" by itself; when the design changed after the last Frame, a reminder says so.
- Every step must be ticked before START BURNING. Each one can be switched off in Device Settings > Job checklist.
- The Start window, with everything it can ask, still fits a 1280 x 720 screen.
- Translated into Czech, Spanish and Russian.

## 0.83.0 (2026-12-23) - beta

Automatic guidelines

- Automatic guidelines: while you drag shapes, their left edge, middle and right edge (and top, middle and bottom) jump into line with those of other shapes and of the bed when they come within 8 pixels.
- A pink guide line shows what they line up with, from one shape to the other.
- Hold Alt while dragging to move freely; Ctrl+Shift fine moves and Snap to Grid are not changed by the guidelines.
- Edit > Settings > Automatic guidelines turns them off (on by default).
- Translated into Czech, Spanish and Russian.

## 0.82.0 (2026-12-23) - beta

Beginner Mode

- Beginner Mode: a new install asks at the first start whether to begin in Beginner Mode or Full Mode. People who have used BurnWorks before are not asked and stay in Full Mode.
- Beginner Mode shows only the everyday tools: drawing shapes, lines and text, pictures (Adjust, Photo Lab, Trace, Bend Text), the makers and product templates, lining up, grouping, merging, flipping and turning, the material, focus and kerf tests, and burning.
- The advanced menus (Web Tools, Sketch, Print and Cut, Distribute, Dock and others), toolbars (Arrange (long), Docking, Modes, Sketch Tools) and panels (Console, Macros, Pages, Variable Text, camera panels, File List, Shape Properties) are hidden; what you had chosen for them comes back in Full Mode.
- STOP, Start, Pause, Resume, Frame and Home are never hidden, and the search box (Ctrl+F) and keyboard shortcuts still reach every command.
- Switch to Full Mode, at the top right beside the search box, shows everything in one click; Window > Beginner Mode switches either way. The choice is remembered, and Help > Reset to Default keeps it.
- Translated into Czech, Spanish and Russian.

## 0.81.0 (2026-12-23) - beta

Kerf finder and Product templates

- Kerf finder (Tools > Makers): cut one test square, measure the piece (and the hole, if you can) with calipers, and BurnWorks works out the kerf. Put it on the layer's Kerf Offset (half the kerf) or into the Box maker in one click, and keep it in a list per material and thickness for next time.
- Product templates (Tools > Makers): round and square coasters, round ornaments, pet tags, dog tags, keychain tags, bookmarks and desk name plates at their usual sizes, ready to cut, with the engraving area and a line of text ready to change.
- Ready-made blanks too: slate coasters, ceramic tiles, cutting boards and tumbler wraps (π × the tumbler's diameter, for a rotary attachment). Their outline goes on a guide layer that is set not to burn, so you can line the blank up with Frame.
- Czech, Spanish and Russian translate all of it.

## 0.80.0 (2026-12-22) - beta

Photo Lab's AI tools, through the AI chat's own service

- Remove background (AI), a new Photo Lab step: the service set up for the AI chat (Claude with your key, an OpenAI-style service, a vision model in Ollama, or your Claude Code session) traces the subject; BurnWorks then snaps the traced edge to the photo's own colours, softens it, and whitens everything else, so it is not burned. Apply on several pictures traces each one.
- Ask the AI for steps: the AI looks at the photo and the material (a preset, or the material you type) and builds the step list, with a sentence on why. Every step stays yours to change before Apply.
- Only a small copy of the photo is sent, only when you press one of these buttons, and only to the service you chose for the AI chat. Photo Lab shows which service it will use.
- Czech, Spanish and Russian translate all of it.

## 0.79.0 (2026-12-22) - beta

Photo Lab: get any photo ready to burn, with material presets, 35 steps and workflows; five new picture modes

- Tools > Photo Lab (also on the right-click menu of a picture): pick a material for a one-click start, or build your own list of steps, and see the photo before, after, or as it will burn (the layer's picture mode at its line interval, a DPI test). Apply changes the selected pictures, one or many at once, on a background thread; Undo puts them back, and pictures keep their size on the design.
- 12 material presets: light wood, dark wood, slate and black stone, painted white tile (NWT), black anodised aluminium, black coated metal, acrylic, glass, leather, dark marble and granite, paper and cardboard, and cork. Each can also set the layer's picture mode and line interval to suit.
- 35 steps. Light and tone: brightness, contrast, exposure, gamma, levels, auto levels, curves, highlights and shadows, local contrast (CLAHE) and dehaze. Colour to grey: grayscale, film black and white, channel mixer, saturation, vibrance, temperature and tint. Detail: sharpen, unsharp mask, clarity and texture. Filters: Gaussian, box, motion, radial and edge-keeping blur, Sobel, Canny and outline edges, erode, dilate, invert, film grain and posterize. Threshold and adaptive threshold. Stylize: vignette, pencil sketch and bloom. Shape and size: circle, oval, heart, star and rounded-box masks with a soft edge, a border, and a sharp 2x or 4x upscale.
- Workflows: steps can be turned on and off, moved up and down and changed at any time; Save workflow writes them to a .bwflow file, and Load workflow uses them on the next photo.
- New picture modes: Ordered 4x4, Blue noise, Sierra, Sierra Lite and Burkes.
- Czech, Spanish and Russian translate all of it.

## 0.78.0 (2026-12-22) - beta

Steadier moving, Corner Radius, keychains and ornaments, shared edges, nesting keep-out zones and relief cleaning

- Moving shapes is steadier. Steady release: if your hand slips a pixel or two as you let go of the mouse button, the shapes go back to where they were before the slip (Settings > Steady release turns it off).
- While dragging shapes: Shift keeps the move straight (across, up and down, or 45 degrees), Ctrl+Shift moves them a tenth as far as the mouse for fine placing, Enter locks them where they are so you can let go anywhere, and Esc puts them back. The keys show along the bottom of the design while you drag (Settings > Move keys hides them). Drawing lines (Shift 5 degree steps), turning and sizing keep their own keys.
- Tools > Corner Radius: rounds, hollows (inverted round) or cuts (chamfer) the sharp corners of lines, rectangles, polygons and stars. Curves stay smooth, and a corner too small for the radius gets a smaller one.
- Tools > Remove Shared Edges: where shapes' outlines lie on top of each other (parts with no gap, a grid of squares), the line is cut once. Nesting's new "Cut shared edges once" (Quick Nest, Padding 0) does it after nesting. Line (cut) layers only.
- True Nest keep-out zones: draw over a knot, clamp or used part of the sheet on tool layer T1 or T2 and select it with the parts. It stays put, and nothing is placed on it.
- Makers > Keychain: one cut outline round a whole name, with a ring for the key ring at the left or on top; the name is engraved.
- Makers > Ornament: a bauble, star, tree or heart with a hanging hole placed clear of the border, a border line and a name or year.
- 3D slice pictures: cleaning passes after the slices go over everything the slices burned, at a lower power you choose, to clear soot and char from the bottom of a relief.
- Project notes: Show before Start puts the notes in the Start window, to be ticked as read before the job can start.
- Arrange > Lock / Unlock (Ctrl+Alt+L) locks the selected shapes, or unlocks them when they are all locked.
- Czech, Spanish and Russian translate all of it.

## 0.77.0 (2026-12-22) - beta

Print line width and print size

- Settings > Print line width: how thick lines are on paper when printing (Ctrl+P, Ctrl+Shift+P); the design's size does not change.
- Settings > Print size: Actual size (for templates and Print and Cut) or Fit to page (as big as the page allows, for a preview or proof).
- Czech, Spanish and Russian translate both.

## 0.76.0 (2026-12-22) - beta

Shape measurements and laser PWM frequency

- Drawing a shape shows its measurements beside it: width and height for rectangles and ellipses, diameter (Ø) and radius (r) for circles, side and radius for polygons, outer and inner radius for stars. On by default; Settings > Shape measurements turns them off.
- Machine Settings > Laser PWM frequency: shows how often the laser switches on and off for part power and writes a new frequency. The setting number ($33 by default) and its unit (Hz or kHz) can be changed for lasers that keep it elsewhere. The old value is kept, with a one-click Put back. The power settings ($30-$32) and motion settings are never written from here.
- Czech, Spanish and Russian translate both.

## 0.75.0 (2026-12-21) - beta

Rotary calculator

- Rotary Setup > Work it out for me: enter the motor's steps per turn, the microstepping and any gearing.
- Use the result as Travel per rotation (BurnWorks fits the job; nothing is written into the laser), or write the steps per mm into the laser ($101 for Y, $103 for A) so the axis counts millimetres round the object or roller.
- The value the laser had is kept, with a one-click Put back for burning flat again (the Phecda's rotary takes the Y motor's place). Travel per rotation is set to match, so a job is never scaled twice.
- Czech, Spanish and Russian translate the new calculator.
- Setup can install with no windows: `BurnWorks-Setup.exe /Q` (it keeps your shortcut choices and does not start BurnWorks; if BurnWorks stays open it stops and changes nothing). Uninstalling can be silent too. This lets BurnWorks be installed with winget.

## 0.74.0 (2026-12-21) - beta

Change speed and power while it burns

- Laser panel: while a job runs, its speed and power show with -10, -1, 100%, +1 and +10 buttons that change them at once (GRBL lasers).
- When the job finishes, BurnWorks offers to save what it really ran at into the layers, so running it again burns the same (Undo takes it back). The job log notes it either way.
- The job itself never changes: the laser scales it, and never burns above its own 100% power or top speed. STOP puts everything back, and every job starts at 100%.
- The practice laser follows speed and power changes too.
- Czech, Spanish and Russian now also translate the Language Packs menu.

## 0.73.0 (2026-12-21) - beta

More Canadian, eh?

- Canadian, eh? (Language menu) says more of BurnWorks the Canadian way: Turf It, Have a Gander, Flip 'er Sideways Like a Pancake, Hibernating Like a Bear, and more. STOP, START BURNING and every safety message stay plain English.

## 0.72.0 (2026-12-21) - beta

Language packs

- Language > Language Packs: add any language from a standard .po file, the format translation programs such as Poedit use.
- Export for Translating saves every BurnWorks word (with the words of the language shown now) to translate or correct. Load a Language Pack adds the finished file and switches to it; a pack can also correct words of a built-in language.
- Get More Languages opens the shared language packs on GitHub. Remove a Language Pack and Open the Languages Folder are in the same menu.
- Chinese, Japanese, Korean, Hindi, Thai and Arabic packs show with fonts that come with Windows.

## 0.71.0 (2026-12-21) - beta

BurnWorks in Russian, and Canadian, eh?

- Language menu: BurnWorks can now be shown in Русский (Russian).
- Just for fun: Canadian, eh? in the Language menu. Some buttons and menus are said the Canadian way (Sorry instead of Cancel, Zamboni for the Eraser, Aboot BurnWorks). STOP, START BURNING and every safety message stay plain English.
- Translations were made with AI help: please report a wrong word on GitHub.

## 0.70.0 (2026-12-21) - beta

BurnWorks in Spanish

- Language menu (also Help > Language): BurnWorks can now be shown in Español (Spanish) too. Menus, buttons, tooltips, windows and messages are translated.
- Translations were made with AI help: please report a wrong word on GitHub.

## 0.69.0 (2026-12-21) - beta

BurnWorks in Czech

- Language menu (also Help > Language): BurnWorks can now be shown in Čeština (Czech). Menus, buttons, tooltips, windows and messages are translated; the choice is remembered and changes at once, no restart.
- Request a Language... opens a request on GitHub for your own language.
- Translations were made with AI help: please report a wrong word on GitHub.

## 0.68.3 (2026-12-20) - beta

The AI chat can send from the side panel

- With the AI chat docked at the left or right, the Send button no longer hides below the bottom of the panel.
- In the side panel, Enter now sends your message, as in the bar along the bottom (Shift+Enter starts a new line).

## 0.68.2 (2026-12-20) - beta

Two fixes found while recording the video

- A star made by the AI chat or an AI agent is now the size asked for (it came out about 24 times too big).
- Ctrl+- and Ctrl+= now zoom the design out and in, as the View menu says, instead of changing the size of the whole window.

## 0.68.1 (2026-12-18) - beta

The new align and merge buttons are easy to find

- Align with Dots, Merge and Make Hole now sit near the top of the tool column, right after the shapes button. On a 1920 x 1080 screen they were below the bottom of the column.
- A button added in a new version now shows where it usually goes, even if you rearranged the buttons, instead of at the very end.
- The hint under the align dots stays inside the design area (it used to run under the side panels near the right edge).

## 0.68.0 (2026-12-18) - beta

Line shapes up with dots, and merge shapes with holes, like Tinkercad.

- Align with Dots (key L, Arrange > Align, or the new button in the tool column): three dots along the top of the selection and three down each side. Point at a dot to see where every shape would go; click it to line them up. Click one of the selected shapes first and the others line up with it (it stays put, marked in orange). Esc or a click on empty space closes the dots.
- Merge (Ctrl+M, Arrange, or the tool column): the selected shapes become one shape. Shapes marked as holes are cut out of it.
- Make Hole / Make Solid (H): marks shapes as holes, drawn grey. A hole on its own still burns like any shape; it only cuts out when merged.
- Unmerge (Ctrl+Shift+U, or Ungroup): gives back the shapes a merged shape was made from, moved, turned and sized as the merged shape has been since. Saved projects keep them.

## 0.67.1 (2026-12-18) - beta

Attach files in the Claude Code chat

- With Claude Code answering the AI chat, the + button beside the chat box attaches files to your message: up to 6. Claude sees pictures, reads drawings such as SVG and G-code, and can put any of them on the design.
- Drag files onto the chat bar to attach them. Dropped anywhere else, they go on the design as before.

## 0.67.0 (2026-12-18) - beta

Attach files in the Claude Code chat

- With Claude Code answering the AI chat, the + button beside the chat box attaches files to your message: up to 6. Claude sees pictures, reads drawings such as SVG and G-code, and can put any of them on the design.
- Files dropped on BurnWorks while that chat is open ask where they go: attached to the chat, or put on the design.

## 0.66.0 (2026-12-18) - beta

Smooth pictures, resize pointers, a bigger trace window and Align to a shape

- Pictures show on the design as smooth shades instead of speckle. View > Pictures as Burn Dots shows the dots the laser will burn.
- The pointer changes to arrows over the size handles and to a hand over the turn dot.
- The Trace window resizes both ways and its picture grows with it. Zoom in with the mouse wheel or the + and - buttons.
- Align can line shapes up with the shape you clicked last, which stays put (marked in orange): Arrange > Align > Line up with. Groups now move as one piece when aligned.

## 0.65.1 (2026-12-18) - beta

Fixed: Claude Code could open without reaching BurnWorks

- Fixed: the first time Claude Code was opened from the AI chat set-up, it could start before BurnWorks was ready and then see none of BurnWorks's tools, so the chat never connected. BurnWorks now gets ready first, and Claude Code waits a few seconds for it.
- If the chat still has not connected after 45 seconds, the walk-through says what to do.

## 0.65.0 (2026-12-18) - beta

Set up Claude Code for you, and fill-then-outline imports

- AI chat: choosing Claude Code now asks one thing: I have Claude Code installed, or Walk me through setting up Claude Code.
- The walk-through checks this PC, installs Claude Code with Anthropic's official installer in a PowerShell window, opens it for you to sign in and shows when the chat is connected. Each step ticks itself off. If the one-click install is blocked, one line to copy and an Open PowerShell button are there.
- Already installed? BurnWorks finds it by itself (or press Find it myself) and opens it, connected to the chat.
- Importing a project file with a layer that fills and then outlines: choose one layer with an outline sub-layer, or two layers with each shape grouped with its copy. Tick Always use this and it is not asked again; Edit > Settings > Import changes it.
- Fixed: a tall window could run past the bottom of a small screen instead of scrolling.

## 0.64.0 (2026-12-17) - beta

The AI can do more of your design work

- AI chat: the AI can now size, turn, copy and line up shapes, join them or cut one out of another, outline them, draw polygons, change and bend text, run text round a circle, trace a picture, and save or export a file when you ask. It still works on the design only and can never start the laser. Each change is one Undo step.
- Apply Path to Text round a circle or other closed shape now always reads the right way up: outside over the top, or inside along the bottom, with a gap you choose. Before, it could come out upside down.
- Fixed: text longer than its line no longer piles up at the end of the line.
- Fixed: a double-click on a number box picks the whole number, so 3 typed over 0.0 is 3 and not 0.3.
- Fixed: a number typed into Width, Height or any other number box is one Undo step, not one for every key.
- Fixed: the Bend box no longer changes its width when the selection changes.

## 0.63.0 (2026-12-17) - beta

Give pictures your own names

- In the Pictures list (under Cuts / Layers, when a design has two or more pictures), double-click a name and type your own, such as "Dog, left side". Enter keeps it, Escape cancels.
- The name is saved with the project, and Undo puts the old one back. The picture file on your computer keeps its own name.
- Leave the box empty to go back to the plain name ("Picture 1", "Picture 2").

## 0.62.0 (2026-12-17) - beta

Put the toolbar buttons in your own order

- Window > Rearrange buttons now covers the top toolbar as well as the tool column: drag any button to the place you want, then press Done. Your order is remembered.
- The dividing lines can be dragged too, so you can make your own groups.
- Reset button order (Window menu) puts everything back as it was.
- When a toolbar down the side is longer than the screen, it scrolls while you drag a button to its end.

## 0.61.0 (2026-12-17) - beta

Big designs and photos are much faster

- Very large designs draw much faster: a trace with a million points is about nine times quicker on screen, and dragging it about three times.
- Start, Preview and the Job Queue no longer freeze the window while a large photo is prepared. Frame with a photo answers at once.
- Preview of a photo job is smooth, also while it plays, and shows the real shades instead of solid black.
- Preview now fits what is burned, so small jobs are no longer tiny in it.
- Making a job from a very detailed trace takes about a quarter of the time. The jobs themselves are unchanged.
- Fixed: the next-step hints could say "That is a whole first job: well done" after only pressing Frame.

## 0.60.0 (2026-12-16) - beta

Material Analyzer: find the right speed and power

- Laser Tools > Material Analyzer: when a Material Test or Interval Test finishes, it opens as a grid of squares. Say what each one did: cut out or not, how the edge or the engraving looks, how deep it burned, how wide the kerf is.
- BurnWorks says whether it was a cut or an engrave test, finds the best square, and saves it as your recommended settings in the Material Library.
- Same material, other thickness? Find settings works out what to try from your own results.
- Over 300 starting settings for about 100 materials on a 10 W diode laser, for cutting, engraving, lines and writing, and photos. They come from the makers' own tables, and each one shows its source.
- Test around it: one click sets up a Material Test around any setting.
- The Material Test window now asks for the material and thickness, and the results of a test can be copied into a spreadsheet.

## 0.59.0 (2026-12-16) - beta

Put joining pins where you want them

- Tools > Add Joining Pin: click a cut line to add a pin, click a pin to remove it, or drag it along the cut. Both pieces always get matching halves, and the page of loose pins follows.
- A design bigger than the bed now shows faint dashed lines where it will be split, while you draw. Settings can turn them off.
- Pins can go closer to an edge, and two pins can no longer overlap where cuts cross.
- Undo after a split, then open Split onto Plates again: your cuts and pins are still there.
- Fixed: long menus ran off the bottom of the screen, so the last items of the Tools menu could not be reached on smaller screens. Menus now scroll.

## 0.58.0 (2026-12-16) - beta

Puzzle joints and flat pins

- Split onto Plates has a Puzzle joint: rounded tabs all along the cut, like a jigsaw. The pieces lock together and there is much more edge to glue.
- Flat pins: slots are cut across each joint, half in each piece. Lay the pieces side by side, drop in pins cut from scrap, and glue. Choose Bow-tie pins, which also stop the pieces pulling apart, or Straight pins. The pins get their own page, and you choose their length and width.
- The window shows every tab and slot on the design before you split, and says how to set Kerf Offset for a tight fit.
- The holes and joining strips from 0.57.0 are still there, under Pins > Holes.

## 0.57.0 (2026-12-16) - beta

Big designs and photos, split onto plates

- Split onto Plates (Arrange menu) now splits photos too: each piece is burned, then cut out, and fits the next one. Before, only shapes could be split.
- Alignment pin holes: matching holes on both sides of every cut. A page of joining strips with the same holes comes with them: put a strip behind the cut, push pins through both, and glue.
- Use your own sheet size when your material is smaller than the bed.
- The window shows the whole design with the real joints and pin holes on it. Drag the orange lines to move the cuts. Your choices are remembered.
- Importing a drawing bigger than the bed offers to split it, next to Fit on the bed.
- Fixed: page tabs ran off the right side when a project had many pages. They now wrap onto more rows.
- Fixed: cropping or masking a picture on a negative layer, or one made darker, left its outside to be burned.
- Fixed: lines split across two plates had a gap of up to half a millimetre at the cut.

## 0.56.0 (2026-12-15) - beta

Your projects come back

- The saved projects you had open come back when BurnWorks starts, each in its own build plate tab, with the one you were working on in front. Settings > Projects turns this off.
- A project you double-click opens in a tab of its own and no longer takes the place of another. If it is already open, its tab is shown.
- If a project was moved or its drive is not connected, BurnWorks says which one and opens the rest.

## 0.55.0 (2026-12-15) - beta

Auto overscan

- Overscanning has an Auto setting (double-click a Fill or Image layer). BurnWorks works out how far the head must run past each line from the layer speed and how fast your laser speeds up, so it burns at full speed from edge to edge. The fixed 2.5 mm was too short at high speeds, which can leave dark edges.
- New layers start with Auto. Saved projects and the layer settings BurnWorks remembers keep their own distance: tick Auto to change them, or untick it to type your own.
- Auto needs a connected GRBL laser, which reports how fast it speeds up. With other lasers your own distance is used. A longer run-up makes a fill take longer.

## 0.54.0 (2026-12-15) - beta

Build plate tabs

- Build plate tabs: press + above the design (or File > New Build Plate) to open another project in its own tab. Set up the next job while one is burning: a running burn never changes. Each tab has its own design, file, layers, undo and view.
- The tab that is burning shows how far it is, and the Start window names the build plate you are about to burn.
- Closing a tab, or BurnWorks, asks about every build plate with unsaved changes.
- A project file dropped on the window opens on a new build plate when this one is not empty. Before, it was refused if you had unsaved changes.
- Copy on one build plate and paste on another.
- Time left is right for short jobs with several passes. Before, it could show half of the real time.
- The plate tick and the job log belong to the design that burned. Before, they used the design on screen at the end, also for queued and test jobs. The phone page names the right job too.
- Auto-save keeps a copy of every build plate. Not now really keeps the copy for next time, and a second BurnWorks window no longer offers the copies of the first.

## 0.53.0 (2026-12-15) - beta

Claude Code in the AI chat

- AI chat: your own Claude Code session can now answer it. In the chat press Set up, choose Claude Code and Save, then press Open Claude Code. No key and no session id is needed. The services with a key, and Ollama, work as before.
- A session you already have can join too: copy the command and the words from Use a session you already have. Other AI agents that speak MCP can join the same way, with the new chat tool.
- The chat shows whether Claude Code is connected, waiting or working, and Stop has its next design change refused. It can change the design only: it can never start, frame or fire the laser.
- AI agents can put a shape on another layer, instead of deleting it and drawing it again.
- Circles have their exact size. Before, a circle could show, and burn, up to 0.02 mm too small.

## 0.52.0 (2026-12-15) - beta

Set Home Here, and job times that match

- Set Home Here (Laser panel and Laser Tools menu): when the head is already in the home corner but BurnWorks shows it somewhere else, this makes where it stands now X 0, Y 0. Nothing moves. It asks first, Undo Set Home puts it back, and it is kept after a STOP.
- Home is greyed out on a laser that has homing turned off, and says what to do instead. Before, the laser just refused the command.
- Job time: the estimate now follows your laser's own acceleration, top speed and corner settings. Before, jobs with many short lines (curved or bent text) could show more than twice the real time. What BurnWorks had learned from earlier jobs starts fresh, because it was compared with the old estimate.
- Detailed jobs run more smoothly: commands are now sent to the laser several times more often while a job runs, so the head does not have to wait for them.
- The practice laser speeds up, slows down for corners and stops like a real one, and follows arcs (G2, G3) in G-code files.

## 0.51.0 (2026-12-15) - beta

Bend Text: curve text around a circle

- Bend Text: select a piece of text and drag the blue dot in its middle up to bend it like a rainbow, or down to bend it like a smile. Double-click the dot to make it straight again. Or type the angle in Bend on the Text Options toolbar, or use Tools > Bend Text.
- With Distort ticked the letters curve with the circle; without it each letter keeps its shape. Bent text stays text: you can still change the words, font and size, and the bend is saved with the project.
- Search: typing be suggests bend first, and bend finds Bend Text first.

## 0.50.0 (2026-12-15) - beta

Number boxes fixed: a double-click types into the box you clicked

- Double-clicking a number box and typing now always goes into that box. Before, the box got narrower as typing started, the box beside it slid under the mouse, and the second click landed there (a double-click on the bed width typed into the height). Every number box in BurnWorks keeps its size while you type.

## 0.49.0 (2026-12-15) - beta

Angle and length while drawing lines, an eraser for lines, and a Bed size button.

- Line angle: while drawing with the line tool, the angle of the next line shows by the mouse and by the last point (0 straight up, 90 right, 180 down, 270 left). Hold Shift for 5 degree steps, Ctrl for 10. Turn it off in Edit > Settings > Line angle.
- Line length: the length of the line being drawn shows beside its middle, clear of the line. Turn it off in Edit > Settings > Line length.
- The Eraser now rubs out part of plain lines too, splitting them where you erase. Its Width slider is in the Numbers bar, the row just above the design.
- Laser panel: a Bed size button shows the bed size in use; a click opens Settings at Bed size, for a laser that moves further than it reports.
- When a frame would leave the bed, the message now gives the bed size and how to fix it.

## 0.48.0 (2026-12-15) - beta

Bug reporting fixed, every window fits the screen, and a smarter search.

- Bug reporting is fixed: Help > Report a Problem and Help > Submit Feature Request now open the BurnWorks Issues page on GitHub, where you press New issue.
- Every window and dialog fits the screen: windows too tall for the screen get a scroll bar, and the Trace window puts its settings beside the preview.
- The first start opens BurnWorks maximised, and so does Help > Reset to Default.
- Search ranks the best match first (vectorize finds Trace Image, circle finds Circle); Enter uses the best match, and clicking the design closes the results.
- Traced outlines go on a line layer, never on a picture layer.
- The next-step hint waits until the release notes are closed.

## 0.47.0 (2026-12-15) - beta

Release notes in the app, and a Search box beside Help

- **Release notes:** the first time a new version opens, its release notes show in a window that scrolls, with every version listed, the newest at the top. Help > Release Notes shows them again any time.
- **Search box** at the right of the menus, just after Help. Click it or press **Ctrl+F**, type a word, and the results drop down below it in three groups:
  - **Settings**: a click opens Settings showing just that setting.
  - **Panels**: a click opens the panel (Laser, Move, Cuts / Layers...).
  - **Commands**: a click uses the command straight away (Circle picks the Circle tool, Ungroup ungroups). A greyed-out one says on hover why, for example 'select a picture first'.
- **Hover over any result** to see where it lives (for example 'Where: Arrange > Break Apart, Shortcut: Alt+B', or 'Where: Edit > Settings > Bed size') and what it does.
- **Search knows other words** that other laser programs and plain English use: vectorize, outline or bitmap to vector find Trace Image; engrave finds fill and image modes; weld or combine find the joining tools; workspace or table finds Bed size; dark mode or night finds Theme; scale or resize find sizes; flip and mirror, rotate and turn, colour and color find each other.
- **Suggestions while you type:** a row of words finishes the one you are typing (rot offers rotate, rotary). A word that finds nothing gets **Did you mean**: rotaet offers rotate. Click a suggestion to use it.
- Several words narrow the search: snap grid finds only grid snapping. Esc clears it.
- Edit > Settings also has its own **Find a setting** box at the top (Show all brings the whole list back), with the same extra words.

## 0.46.0 (2026-12-15) - beta

Circle tool, centre snapping, rotate fixes, paste pictures, Find

- Circle tool: drag out from the middle. Start on another shape's centre (it snaps there) to put a circle round it. Hold Shift with Ellipse or Rectangle for a perfect circle or square.
- Moving a shape with Snap to objects on: its middle jumps to another shape's middle when close, so a circle drops straight onto the middle of a traced drawing.
- The Rotate box turns shapes where they sit. The round rotate handle snaps to 45 and 90 degrees when close; Shift turns in 15 degree steps; Alt is freehand.
- Ungroup also splits a traced or imported shape into its pieces, so stray specks can be deleted.
- Ctrl+V pastes a picture copied in another program (a screenshot, Snagit, Paint) onto the design. Edit > Paste does too.
- Ctrl+F (Edit > Find a Command or Setting) finds any command, panel or setting by a word. Settings has its own Find a setting box and scrolls on small screens.
- Settings > Bed size: type your bed's width and height (used when set; otherwise the size the laser reports). Settings > Job start points to Start From and Job Origin in the Laser panel.
- Help > Report a Problem opens the GitHub page in your browser on every PC.

## 0.45.0 (2026-12-14) - beta

Everything is remembered, Reset to Default, right-click with any tool

- Every change is kept when BurnWorks closes and opens again: the window's size, place and maximised state, which side panels and toolbars are open, the side panel width, button order, the AI chat bar's place, layer speed and power, and all settings.
- One setting that is out of range no longer throws away all your settings at start; only that one goes back to the usual value.
- Help > Reset to Default puts every setting, toolbar, panel and the window back to the usual ones, after a confirm screen. Designs, libraries, macros, devices and the AI set-up are kept.
- The right-click menu on the design now opens with any tool, and also when the mouse moves a little during the click. Trace Image is always in it.
- The up and down arrows next to numbers are bigger and easier to see. New start-up tips: clicking a layer selects its shapes, drag right or left to select, right-click for the quick menu.

## 0.44.0 (2026-12-14) - beta

AI chat bar, and galvo lasers (experimental)

- AI chat bar: ask an AI to change the design in plain words. It docks to any edge of the window (drag its grip), and its arrow opens and closes the conversation. The first click into it opens the set-up: Claude with your own key, any OpenAI-style service, or a free model on this PC with Ollama. It changes the design only through BurnWorks's design tools (Ctrl+Z undoes each change) and can never start, frame or fire the laser. Window > AI Chat bar shows or hides it.
- Galvo lasers (experimental): Laser panel > More laser types > Galvo laser has the lens field size, source, frequency, lens correction, speeds and delays. Practice galvo runs jobs on a pretend galvo at real speed. Connect galvo (USB) talks to LMC boards (the kind EZCAD uses) through Windows' WinUSB driver (install it for the board with Zadig); until it is checked on a real galvo, its laser stays OFF and Frame traces with the red aiming light only.

## 0.43.0 (2026-12-14) - beta

AI agents over stdio, and drag a selection box from inside an outline

- Select tool: start a drag in the empty middle of an outline (such as a sign's panel round some letters) to draw a selection box; it no longer grabs the outline. Pressing on an outline's line still moves it, and a plain click inside still selects it.
- AI agents: an agent can now start BurnWorks.exe --mcp-stdio, so the secret key stays out of the agent's settings. Edit > Settings > AI agents has a Copy the stdio command button, and Help > Connect an AI agent opens that window. Agents still cannot start, frame or fire the laser.

## 0.42.0 (2026-12-14) - beta

Put the tool buttons in your own order

- Right-click the grip at the top of the tool column (or use the Window menu) and choose Rearrange buttons. The buttons stop working as tools while you drag them into the order you like; press Done when finished.
- Your order is saved with your settings. Reset button order puts the usual order back.

## 0.41.0 (2026-12-14) - beta

Trace over pictures: trace box on the design, picture Show and names, measures that stay on pictures

- Trace: with the Trace window open, drag over the picture on the design to choose the part to trace; the box shows on the design.
- Pictures list: each picture shows its file name; Show off hides a picture and leaves it out of the burn.
- Measure: drag, or click two points. A measure started on a picture stays on it and resizes with it, so you can resize the picture until it reads the right size, or type the real length and press Scale picture to match. Lengths follow mm or inches.
- Left tool column: Magic Wand, Box Select, Lasso, Polygon Lasso, Magnet Lasso and Trace Image each have their own button and icon; the selection actions (erase, keep only, invert, cut line) are in the button next to them.

## 0.40.0 (2026-12-14) - beta

Box Select to trim pictures

- Box Select (Tools > Picture Selection, and the picture selection button): drag a box over a picture, then Keep Only Selected Area trims the picture to it, or Erase Selected Area whitens it.
- The Pictures list in Cuts / Layers shows a small picture of each picture.

## 0.39.0 (2026-12-14) - beta

Pictures list and see-through pictures

- Pictures list in Cuts / Layers when two or more pictures are on the bed: select a picture, move it Up or Down the stack, Lock it, and fade it.
- See-through (also in Shape Properties): shows a picture faded on the design so lines drawn or traced over it are easy to see. It never changes the burn, and is saved with the project.

## 0.38.0 (2026-12-14) - beta

Connect a real K40 (laser off)

- K40 with M2 Nano board (experimental): Connect K40 (USB) uses the CH341PAR driver from the chip maker, WCH (K40 lasers usually come with it), so other K40 programs keep working.
- Until BurnWorks's K40 support has been checked on a real machine, a real K40's laser stays OFF: Home, jogging and framing only. Practice K40 still burns.
- Without the driver, BurnWorks says which one to install.

## 0.37.0 (2026-12-14) - beta

Tidier Laser panel and a Magic Wand that sees what you see

- Magic Wand: it now compares the picture as it looks on the design, after Adjust Image's brightness, contrast, gamma and sharpening.
- Laser panel: the Devices / port / Refresh row wraps onto two lines in a narrow panel, so the text of the LaserPecker and K40 sections no longer runs off the right edge.

## 0.36.0 (2026-12-14) - beta

Practice K40

- K40 with M2 Nano board (experimental) in the Laser panel: type the bed size, then Practice K40 tries the K40's way of working at real speed (Home first; power set with the machine's knob; any power above 0% means beam on).
- While a K40 is connected, the Laser panel reminds you the power is set on the machine.
- A real K40 over USB is not connected yet: its support has not been checked on a real machine.
- The Laser panel no longer offers "Unlock only" on a K40: it must be homed, because it does not report where its head is.

## 0.35.0 (2026-12-14) - beta

Handling that works the way laser users expect

- Box select colours: dragged right the box is red (only shapes wholly inside); dragged left it is green (every shape it touches). Both are see-through.
- Selecting: Shift-click only adds (a selected shape stays selected); Ctrl-click adds or takes away. Shift + box adds; Ctrl + box flips each shape in it.
- Right-click on the design no longer changes the selection. The menu works on what is selected, in the usual order: Windows, Cut, Copy, Paste, Paste in Place, Duplicate, Delete, Select All, Group, Ungroup, Lock, Convert to Path, Convert to Bitmap, Add To Art Library, Preview, Trace Image / Adjust Image / Save Processed Bitmap (pictures), Show Properties.
- Arrows beside numbers: Ctrl now gives ten times the step (it was Shift); Shift changes nothing. The mouse wheel over a number changes it one step a notch.
- Layer arrows step 300 mm/min (5 mm/s) for speed and 2.5% for power.
- Right-click a layer in Cuts / Layers: Disable This Layer, Disable All Layers But This One, Hide This Layer, Hide All Layers But This One, Select All Shapes in This Layer, Flash Shapes in This Layer.
- Layer settings: each colour starts as you last set it, even after closing BurnWorks. The setting is now Load default layer settings on New or restart (off by default); turn it on to start every design from your Make Default settings.

## 0.34.0 (2026-12-14) - beta

Everyday handling: box select by drag direction, right-click menu, arrows, quicker layers, full Light theme

- Box select: drag to the right to pick only shapes wholly inside the box (solid box); drag to the left to pick every shape the box touches (dashed box).
- Right-click the design for a quick menu: Trace, Adjust Picture, Undo, Cut, Copy, Paste, Duplicate, Delete, Group, Convert to Path, Break Apart, Offset, Weld, flips and turns, Align, Arrange, Move to Layer, Lock and Zoom to Selection. A right click on a shape selects it first.
- Small up/down arrows beside XPos, YPos, Width, Height and Rotate: 1 mm (or 1 degree) a click, Shift 10, Ctrl 0.1; hold to repeat. One press is one undo step.
- Cuts / Layers: change speed and power right in each layer's row, with arrows (100 mm/min or 1 mm/s, and 1% a click). Power never goes above 100%.
- Click a layer in Cuts / Layers to select all its shapes; Shift- or Ctrl-click adds another layer, or takes one away.
- Layer settings are remembered: a colour you set to 3300 mm/min and 50% starts the next design the same way (Settings > Remember layer settings, on by default).
- Light theme now reaches the design area: light bed, grid and rulers, dark selection box, and line colours deep enough to see on white.
- The side panels' width is remembered between sessions. Move and Console now start in the lower group beside Laser (a layout you arranged yourself is kept).

## 0.33.0 (2026-12-14) - beta

LaserPecker LX1 (experimental)

- Experimental: the Laser panel has a LaserPecker section. The LX1 (USB cable) connects through its G-code. It has not been tried on a real LX1 yet, so BurnWorks keeps its laser OFF: you can move it and frame jobs (the outline is traced with the laser off), but nothing burns until its settings have been checked on a real machine. There is a practice LX1 to try it.
- The LP1 (Bluetooth only) and the LP2, LP3 and LP4 (which use the maker's own command language, not G-code) cannot be used, and BurnWorks says why instead of guessing at commands.

## 0.32.0 (2026-12-14) - beta

Job queue

- New: Laser Tools > Job Queue. Line up jobs to burn one after another: the design on screen, saved projects or G-code files, each with how many copies and a note for whoever is at the laser (for example: change to 3 mm plywood). Each job is a frozen copy taken when you add it; Refresh takes a new one. It shows the time left for the whole queue.
- The queue never starts a job by itself. When a job finishes it shows the next one, with its note, and waits. Start next makes and checks the job exactly as Start does and opens the Start window: nothing burns until you tick the checks and press START BURNING.
- STOP pauses the queue and holds the stopped job, so it is never burned again from the start by mistake. The queue is kept when BurnWorks closes; a job that was burning when it closed comes back held.
- Fix: a job started straight after the previous one finished could be sent while the head was still moving back to its finish position; the laser refused it and it stopped. A job now waits for the head to stand still (STOP still cancels it), and START BURNING waits for that too.

## 0.31.0 (2026-12-14) - beta

Network cameras

- The Camera panel can now use a camera on your network as well as a USB camera. Press Network cameras, add the camera's picture (snapshot) or MJPEG address, and its user name and password if it has one. It then appears in the camera list after the USB cameras, and lens correction, alignment and the overlay work the same.
- Test shows one picture from the camera before you save it. Plain http addresses work; for https or RTSP (video) addresses, BurnWorks says which kind of address to use instead. A camera that drops out is reconnected; live view stops with a message if it stays away for two minutes.

## 0.30.0 (2026-12-14) - beta

Watch a job from your phone (with STOP)

- New, off unless you turn it on: Laser Tools > Watch from Phone. A phone or tablet on the same home Wi-Fi can follow a job: progress, time left, the layer being burned, the design with the burned part in orange, the head position and the live camera. Scan the code shown in BurnWorks and type the PIN.
- The phone page has STOP (the same stop as F9) and Pause only. It cannot start, resume, move, frame or fire the laser: that is always done in BurnWorks on the PC. It is not an emergency stop, because Wi-Fi can drop: stay where you can reach the laser.
- The page opens only on home network addresses (like 192.168.x.x), never on a public one, needs the PIN, and slows down anyone guessing it. Help > Getting Started has a new chapter about it.

## 0.29.0 (2026-12-14) - beta

Open project files (.lbrn, .lbrn2) from other laser programs

- File > Open and File > Import now read project files saved as .lbrn or .lbrn2. Rectangles, ellipses, lines and curves, groups, pictures kept inside the file, and text that was saved with its outline all come in where they were.
- Each layer keeps its settings from the file: name, Line / Fill / Offset Fill / Image mode, speed, power, passes, interval, angle, cross-hatch and dithering. Opening makes a new, unnamed design, so the original file is never written over; importing puts each layer on a free BurnWorks layer.
- Power is never set above 100%. Anything that could not be brought in (text without its outline, pictures the file only names, shapes BurnWorks does not use) is listed afterwards with how to fix it. Damaged or very large files are refused with a message instead of hanging.

## 0.28.0 (2026-12-14) - beta

AI agents can work on your design (you still press Start)

- New, off unless you turn it on: Edit > Settings > AI agents. An AI agent on this PC that speaks MCP (such as Claude Code) can look at your design, add shapes, lines and text, move and delete shapes, set a layer's mode, speed, power and passes, import files and save the project. The Details window has a ready-made command to connect Claude Code.
- An agent can never start, frame or fire the laser, or move the head: there is no such tool. You check the design and press Start yourself. Every change an agent makes can be undone with Ctrl+Z, and the AI agents window lists what agents did.
- Agents need the secret key shown in the AI agents window. Exported preference files never include the key, and importing someone else's preferences never turns agents on.

## 0.27.0 (2026-12-14) - beta

Knife, Eraser and Freehand; fill the bed with copies

- Knife (Tools menu, or the knife button): drag a straight line across closed shapes to cut them in two. With shapes selected, only those are cut. The pieces are selected afterwards, ready to move apart.
- Eraser: drag over closed shapes to rub part of them away. Set its width in the Numbers bar. A shape rubbed out completely is removed. Ctrl+Z undoes it.
- Freehand (the pencil button): drag to draw a line. It is smoothed when you let go. End near where you started to make a closed shape.
- Grid / Array: a new Fill the bed button sets Columns and Rows to as many copies as fit on the bed, with the spacing you chose.

## 0.26.0 (2026-12-14) - beta

Export PDF and PNG; tool outlines that follow the sliders

- File > Export > PDF document: a one-page PDF at true size. Shapes stay sharp lines in their layer colours, filled where the layer fills, with your pictures. It prints at 100% scale.
- File > Export > PNG picture: a picture of the design at the resolution you choose (96 to 1000 DPI or your own), on white or a see-through background, with smooth edges. The resolution is saved in the file, so it prints at true size.
- Outline Objects from Photo: once the tools are found, the outlines update by themselves as you move Background, Sensitivity, Clearance, Smoothing, Ignore smaller than or Fill holes. No more Update button. Clearance, Smoothing and Ignore smaller than are now sliders.

## 0.25.0 (2026-12-13) - beta

Trace by colour, Magic Wand, Lasso and Magnet Lasso for pictures

- Trace by colour: in Trace picture, choose Trace by colour, click a colour on the preview, and set Tolerance. Only that colour is traced, even where it is as light or dark as the colours round it. Pictures now keep their colours for this (pictures imported with an older version: import them again).
- Picture selection tools (Tools > Picture Selection, or the wand button): Magic Wand (click a shade; Tolerance and Contiguous), Lasso (drag round a part), Polygon Lasso (click corners) and Magnet Lasso (drag along an edge and the line snaps to it). Shift adds to the selection, Alt takes away, Esc clears.
- With a selection: Erase it (it turns white and never burns), Keep only it (the picture is trimmed to it), Invert it, or turn it into a cut line. Cut lines from a selection are smooth, not stair-stepped.
- Trace picture's mode choices are now named Trace by shade and Trace by colour.

## 0.24.0 (2026-12-13) - beta

Trace like a cutting program, makers, more bar codes, HPGL and G-code import

- Trace picture is rebuilt: a live preview shows what will be traced in yellow and updates as you drag. New High pass (finds what is darker than its surroundings, good for photos with uneven light), Low pass (smoothing) and Scale sliders. Drag a box on the preview to trace only that part of the picture. Three ways to finish: Trace, Trace outer edge (no holes), and Trace and detach (also cuts the picture down to the traced part). The Trace button has a new moth icon.
- New makers (Tools > Makers): spur gears, signs (rectangle, rounded, oval, arch or banner, with text, an optional border and hanging holes), and packaging (tuck-end boxes, trays, trays with lids).
- Bar codes: Data Matrix (all 30 square sizes), UPC-A and UPC-E, next to QR, Code 128, Code 39 and EAN.
- Import HPGL plot files (.plt, .hpgl, .hgl): each pen comes in on its own layer.
- Import a G-code file as shapes you can edit (.gcode, .nc, .gc, .ngc, .tap): the lines it burns, one layer per power level (picture engravings on one layer). Run G-code in the Laser panel still sends a file as it is.
- Fixed: the finishing tune could make a real laser answer error 9 for every note, because it was sent while the head was still moving to the finish position. It now waits until the laser is idle there. Repeated refusals now show as one message.
- Fixed: Trace with 'Delete the picture after tracing' could crash when many shapes were traced.

## 0.23.0 (2026-12-13) - beta

BurnCraft is now BurnWorks; experimental Ruida and Marlin support

- New name: BurnCraft is now called BurnWorks (another project already uses the BurnCraft name). Setup replaces an installed BurnCraft and keeps your shortcut choices; your settings (materials, devices, macros, presets, layout) are copied over the first time BurnWorks starts. Project files are still .bcraft. New home: github.com/BurnWorksApp/BurnWorks (old links still work).
- EXPERIMENTAL, not yet tested on real hardware: Ruida CO2 lasers over the network (Laser panel > CO2 laser on the network). STOP is sent two ways and repeated until the laser reports it stopped. Please use the laser's own emergency stop and report how it goes.
- EXPERIMENTAL, not yet tested on real hardware: Marlin lasers built with the emergency parser. BurnWorks notices Marlin by itself and switches to Marlin commands while idle. Type your power scale and bed size (, , ) in the Console after connecting.
- FluidNC lasers that don't report their settings now get a clear message: update FluidNC to 3.7.13 or newer.
- Safer controller recognition: a GRBL laser can never be mistaken for another controller because of a message it prints, and BurnWorks never switches controller language during a job.

## 0.22.0 (2026-12-13) - beta

Knows which laser controller it is talking to

- BurnCraft recognises the laser's controller (GRBL 1.1, grblHAL or FluidNC) and shows it in the Laser panel and in the Support File
- grblHAL and FluidNC work like GRBL 1.1; they are less tested, so please report how they do
- Controllers BurnCraft cannot control yet (Marlin, Smoothieware, GRBL older than 1.1) get nothing sent to them at all, because STOP may not work on them; a red bar says so and how to fix it

## 0.21.0 (2026-12-13) - beta

Updates made easy

- Help > Update BurnCraft checks GitHub for a newer version and offers the download
- When BurnCraft starts and the computer is on the internet, it quietly checks for a new version and asks if you want it (Settings > Updates turns this off; Skip this version is offered)
- Setup closes BurnCraft for you when it is open, after BurnCraft asks whether to save your work, then carries on installing
- BurnCraft will not close while the laser may be on

## 0.20.1 (2026-12-13) - beta

Menu items and drawer outlines back

- Brought back Web Tools > Cuttle, Arrange > Nest Shapes and the My Laser Tools menu
- The built-in drawer outlines (VersaStack / TSTAK, PACKOUT, Systainer and others) are in every copy of BurnCraft, including the one on GitHub

## 0.20.0 (2026-12-13) - beta

Easier connecting, next-step hints, and help on GitHub

- Connecting is simpler: while no laser is connected, the connect buttons are at the top of the Laser panel
- Connect to real laser finds the laser by itself when only one USB device is plugged in, and says what to do when it cannot
- Manage Devices: Use and connect loads your laser's settings and connects in one press; Find my laser has a Connect button next to each port
- New next-step hints: an orange box with an arrow points at what to do next, from connecting to your first job. Hide for now, or Don't show these again; Help > Show Next-Step Hints brings them back
- Help menu regrouped: Ask a Question, Request a Feature, Report a Problem and Get the Newest Version open BurnCraft's GitHub pages in your browser
- Help > Troubleshooting holds the debug log, Show Shape Points, Performance and Make a Support File
- Removed menu items that did nothing or repeated others, and renamed the web links menu to My Web Links

## 0.19.0 (2026-12-13) - beta

Your cut insert sets the size of a tool photo

- Outline Objects from Photo has a new way to get true size: E. A shape from the library (your cut insert)
- Lay your tools on an insert you cut from an Art Library shape (like the VersaStack / TSTAK drawer) and photograph it on a floor of a different shade
- BurnCraft finds the insert's edges (round corners are fine), straightens the photo from them and measures from the shape's real size
- It picks the library shape whose proportions match, or you choose it (best when two drawers are a similar shape)
- Add to design puts each pocket where its tool lay on the insert, with the insert's outline to line up with your piece
- New tutorial: E. Your cut insert

## 0.18.0 (2026-12-13) - beta

A tune when the job is done

- New optional tick box in the Start window: play a tune when this job finishes (not needed to start)
- The laser's motors play it with the laser off, moving a few mm back and forth along X, never within 5 mm of the bed's edges
- 10 tunes to choose from in Device Settings (all old enough to be free to use), or type your own notes; every tune is 15 seconds or less
- Play it now button in Device Settings to hear the chosen tune
- A stopped job never plays its tune; STOP ends a tune at once
- The practice laser now reports steps per mm (80), like the Phecda

## 0.17.6 (2026-12-13) - beta

Setup opens BurnCraft when it finishes; framing you can set

- Setup's two pin boxes are gone (Windows does not let a program pin itself, and the extra steps got in the way)
- New tick box, on by default: Open BurnCraft when Setup finishes
- Old pin choices saved by 0.17.4 and 0.17.5 are cleared on update
- Frame continuously now also repeats framing with the low framing power, not only laser-off framing
- New Frame speed setting (Device Settings), saved between sessions; framing used the jog speed before
- The framing power is remembered for next time when it is 0.5% or less; higher values last until BurnCraft closes
- Stop framing button in the Material Test and Interval Test windows while the frame is going round
- Device Settings warns that below about 1% many lasers give no visible light

## 0.17.5 (2026-12-13) - beta

Debug log you can find, and clearer pinning in Setup

- Help > Enable Debug Log... now asks where to save the log (it starts in Documents) and says where it went
- The debug log also saves the laser messages from before it was switched on, so nothing from connecting is missed
- While the debug log runs, the title bar says [DEBUG LOG ON], and Help shows Turn Off Debug Log
- Setup's pin boxes now say Show me how to pin, because Windows does not let any program pin itself
- After installing, Setup gives three short steps: press Windows, type BurnCraft, right-click and pin

## 0.17.4 (2026-12-11) - beta

Setup asks which shortcuts you want

- Setup now asks with tick boxes: Add BurnCraft to the Start menu, Put a BurnCraft icon on the desktop, Pin BurnCraft to Start, and Pin BurnCraft to the taskbar.
- Windows only lets you pin programs yourself, so when a pin box is ticked Setup opens a window with BurnCraft highlighted and says the one click to make.
- Updates remember your choices. Unticking a box on an update removes that shortcut.

## 0.17.3 (2026-12-11) - beta

Clear signs when the laser is not ready

- When the laser is connected but can't take a job, a big coloured box now says why, with the fix button right in it: Clear the stop after STOP, Home (or Unlock) when the laser starts up locked, Read settings again while it is still reporting in, Disconnect when the connection is lost.
- The box shows at the top of the Laser panel and in the Material Test and Interval Test windows, right next to Frame and Start.
- When Frame or Start is off for another reason (no laser connected, Rotary on, a job already waiting), the test windows now say so under the buttons instead of only in the hover text.
- Fixed: the notes for some earlier versions in this list were run together on one line.

## 0.17.2 (2026-12-11) - beta

Windows' own file windows; tool photos in a box

- Every Open, Save, Import and Export now uses the normal Windows file window (the one File Explorer uses). BurnCraft keeps drawing and STOP keeps working while it is open. Saving a laser file asks for the 100% power number first.
- Outline Objects from Photo keeps the photo's colour: Detect contrasting colours now finds coloured handles on a dark box.
- New: Compare with an empty photo. Take a second photo of the same place without the tools; whatever changed is a tool. Works for tools sitting in their box. Small misalignment (up to about 2 mm) is corrected by itself.
- When the background cannot be told apart from the tools, it now says so plainly, with How to fix it, instead of outlining a few specks.

## 0.17.1 (2026-12-06) - beta

Continue after STOP: fixes from the hand check

- The Laser panel says Align dot on while the dot is on (it said Ready).
- Align now says how far the material moved at the spots themselves (it showed the shift measured from the bed's corner, which looks much bigger when there is any turn).
- The Continue after STOP window scrolls instead of growing past the screen.
- A continued burn shows its progress and time left, like any burn.

## 0.17.0 (2026-12-05) - beta

Continue after STOP, with Align

- Laser panel > Continue the stopped burn...: a burn that STOP interrupted starts again 16 lines before the last line the laser confirmed, with the laser off on the way there and the power, speed and air that were in force. You tick that it is safe first.
- If the laser was moving when STOP was pressed it needs Home first, or Align.
- Align: the laser's own low-power dot (0.5% to start, asks above 5%, never above 100%) shows where spots already burned should be; move it onto each mark. From 2 or more spots BurnCraft shows how far the material moved or turned, with each spot's error, and can move the rest of the job to match (small corrections only, never off the bed).
- The dot turns itself off after 30 seconds (the laser controller does this), and on STOP, closing the window, or disconnecting. On a real laser Align shows a warning first: it is new and not yet proven there.
- Safer resets: nothing starts until the laser has restarted after a reset; the dot is only reset once the head stops travelling.
- Practice laser: STOP while moving now raises alarm 3 like a real laser; waits (G4) behave like GRBL.

## 0.16.0 (2026-12-05) - beta

STOP on every monitor, and F9 from any program.

- While the laser may be on, a red STOP window sits at the bottom-right of every monitor, on top of other programs. Clicking it stops the laser at once, without taking you out of the program you are in.
- F9 stops the laser even while another program is in front. BurnCraft only takes F9 while the laser may be on, and gives it back afterwards. If another program already uses F9, the box under STOP says so.
- These run on their own, separate from BurnCraft's main window, so they still stop the laser even if the main window is busy or frozen.
- Under the big STOP: 'Keep STOP on top of other programs'. Turning it off warns you never to leave a laser unattended; it turns itself back on each time the laser starts.
- When a monitor is plugged in or out, the STOP windows are made again for the new set of monitors.

## 0.15.0 (2026-12-05) - beta

Layout presets, panels on either side, and the theme in the Window menu.

- Window > Layout Presets: Standard (the usual), Mirrored (panels on the left, drawing tools down the right; handy for left-handed use) and Compact (every toolbar along the top, for the widest design area).
- Window > Side Panels on the Left puts the panels on the left without changing anything else.
- Window > Theme switches between Dark and Light straight away (also still in Edit > Settings). The design area stays dark in both, so the layer colours stay easy to see.
- Window > Reset to Default Layout gives the Standard preset.

## 0.14.0 (2026-12-05) - beta

Toolbars at any edge.

- Each toolbar has a grip (three dots at its start). Drag it towards an edge of the window: that edge lights up, and the toolbar snaps there when you let go.
- Right-click a grip, or use Window > Toolbar Positions, to pick Top, Bottom, Left or Right from a list.
- Along the top or bottom the buttons run across and wrap onto a second row if needed; down a side they run down and scroll if needed. A toolbar can only be at an edge, so it can never be lost off screen.
- Your places are remembered. Window > Reset to Default Layout puts them back.

## 0.13.0 (2026-12-05) - beta

Side panels you can arrange.

- Drag a panel's tab onto another group, onto a group's edge (which splits it), or out of the side, where it floats as a small window. A floating panel can never be moved outside BurnCraft's window.
- Right-click a tab to float (Eject) or close it. The Window menu still opens and closes panels.
- Your arrangement is remembered. Window > Reset to Default Layout puts back the usual one. A damaged layout file is ignored, not used.
- The big STOP button is not a panel: it stays drawn over everything.
- The earlier upper/lower bar position is not carried over (one-time reset).

## 0.12.8 (2026-12-05) - beta

Window library update; nothing new to learn.

- The library that draws BurnCraft's windows was updated (egui 0.38).
- Fixed: the Sketch window could grow tall enough to cover the Sketch Parameters window, hiding its Add button. It now stays at most about half the screen tall and scrolls inside, and Sketch Parameters comes to the front when it opens.
- All 293 automated tests pass; a check now makes sure the two sketch windows never overlap.

## 0.12.7 (2026-12-05) - beta

Shape library update; nothing new to learn.

- The shape library used for offsets, welds and boolean tools was updated (geo 0.34). Its makers fixed several crashes in weld and boolean operations. Results can differ very slightly in where points are placed. All 293 automated tests pass, including the shape and laser-output checks.

## 0.12.6 (2026-12-05) - beta

Library updates only; nothing new to learn.

- 27 of the open-source libraries BurnCraft is built with were updated to their newest compatible versions (bug fixes from their makers). All 293 automated tests pass.

## 0.12.5 (2026-12-05) - beta

The first beta. No change to how designs or jobs work.

- **License:** BurnCraft is free to use under the PolyForm Shield 1.0.0 license, with additional terms (LICENSE file, installed with the program). Help > Licence says so.
- **Third-party notices:** the licenses of every open-source library BurnCraft is built with are installed as THIRD-PARTY-NOTICES.txt.
- **Help > About** no longer refers to internal test plans.
- **Privacy:** BurnCraft.exe no longer contains the folder names of the computer it was built on.

## 0.12.4 (2026-12-04) - alpha

Fixes from using every 0.10 to 0.12 feature by hand with the mouse in the installed 0.12.3 (practice laser, jobs at true Phecda speed):

- **Text:** typing into a new text piece added your words after the starting word "Text" ("TextHELLO"). Now, when the text window opens, all of its words are picked, so typing replaces them; click in the box to keep them and add to them.
- **Save and export windows:** typing a full path (like C:\...\name.dxf) in the Name box made Save seem to do nothing, because the warning opened behind the window. The warning, with how to fix it, now shows inside the save window.

## 0.12.3 (2026-12-04)

- **Setup:** when updating, the question left out the new version number ("Update BurnCraft from 0.12.1 to"), and the older-version warning did the same. Both now show it, and building the installer now stops if this mistake comes back.

## 0.12.2 (2026-12-04)

Fixes from trying the new features by hand in the installed program:

- **Stencil Bridges:** an O drawn as two separate circles got no bridge when other letters were selected with it. Shapes that sit inside one another are now bridged together; shapes that do not touch are never joined.
- **Makers:** each new box, hinge, comb or puzzle was placed on top of what was already on the bed. New pieces now go in the nearest clear spot.
- **Save and export windows:** the warning about characters a file name cannot contain now says how to fix it.

## 0.12.1 (2026-12-03)

Fixes from a careful review of the 0.12.0 code:

- **PDF import:** a drawing with a very large number of lines could take minutes to read; it now takes seconds. A file that draws one huge part many times is stopped at a sensible limit instead of using up memory.
- **Import Check-up:** with "Check imported drawings for problems" turned off, importing a PDF ran the full check anyway. Now only the notes about what was left out are shown.
- **Stencil Bridges:** an O drawn as two separate circles was wrongly told it needs no bridges. The selected shapes are now checked together and become one bridged shape.
- **Kerf Test Comb:** the remembered label layer is checked against the layers that exist.
## 0.12.0 (2026-12-03)

New tools.

- **The tool column scrolls** when it is taller than the window (mouse wheel over it), and **Sketch Tools** is its own toolbar you can hide (Window > Toolbars).
- **Import Check-up** (Tools, and by itself after each import): finds lines burned twice, outlines broken into pieces, shapes that nearly close, specks, far too many points, a size that cannot be right, and fonts this PC does not have, with a fix button for each. Turn the automatic check off in Settings.
- **Sketch round 2** (Sketch Tools toolbar and the Sketch window):
  - Round Corner and Cut Corner;
  - Trim and Extend;
  - Mirror (the copy stays a mirror image);
  - grid and ring copies;
  - construction lines, which are dashed and never burn.
- **PDF and Illustrator (.ai) import** (File > Import): the lines and shapes on page 1, on layers by colour. The Check-up says what was left out (other pages, text that is not outlines, pictures) and how to fix it.
- **DXF export keeps true arcs:** circles, rounded rectangles and sketch arcs come out as real arcs in CAD programs.
- **BurnCraft Single Line font** (first in the font list): each letter is one stroke, for fast, clean engraving. Use it on a Line layer.
- **Makers** (Tools > Makers, and the new Makers button on the drawing toolbar). Each Make is one Undo step:
  - **Box Maker:** finger-joint boxes from inside or outside sizes, thickness and kerf, with or without a lid.
  - **Living Hinge:** fills the selected shape or makes a rectangle.
  - **Jigsaw Puzzle:** change the pattern number for a different puzzle.
  - **Kerf Test Comb** (also in Laser Tools): slots of slightly different widths with labels on another layer, to find a snug press fit.
  - **Stencil Bridges** (Modifiers toolbar): keeps the middles of letters like O, A and B attached.
- Fixed: seven commands were listed twice in Edit Hotkeys.
## 0.11.0 (2026-12-03)

- **Join Points and Un-snap Point are now buttons** on the drawing toolbar, next to Edit Sketch, and in Tools > Sketch. You no longer need to know the J and U keys. The buttons are greyed out until they can be used; hover over one to see what to pick.
- Greyed-out toolbar buttons are now announced by screen readers, with their name and help, like every other button.

## 0.10.0 (2026-12-03)

New: sketches. A sketch is a drawing made of lines, arcs and smooth curves whose points can be joined, pulled apart, and held by rules and measurements. It burns like any other shape. Find everything under Tools > Sketch, and on the drawing toolbar.

- **Fit-Point Spline:** click points and a smooth curve passes through every one. Click the first point to close it; double-click or press Enter to finish; Backspace takes back a point.
- **3-Point Arc:** click where the arc starts, where it ends, then a point it passes through.
- **Sketch Lines:** click point after point for joined lines. Click an existing sketch point to join to it, or a line or arc to keep the new point on it.
- **Edit Sketch:** drag points or whole pieces and the rules keep holding. Drop one end on another to snap them together. **J** joins picked points, **U** un-snaps a joint so the pieces can be pulled apart, and "Join ends closer than" closes the small gaps that imported drawings often have. Double-click a line or curve to add a point. **Del** deletes.
- **Rules:** Level, Upright, Parallel, Right angle, Equal, Smooth join, Point on, and Fix.
- **Dimensions:** Length, Across, Up, Radius and Angle. Type a number or a sum (for example `width / 2 + 3`, with mm, cm or in).
- **Sketch Parameters:** named values such as `width = 80`. Change one and every dimension that uses it follows.
- **Convert to Sketch:** turns any shape, including an imported SVG, into lines, arcs and smooth curves within 0.02 mm, so it can be edited the same way.
- A rule that can't be met together with the others is refused, nothing changes, and the message says how to fix it.
- Sketches save in project files and export to SVG as exact curves.
- Edit Nodes on a sketch opens Edit Sketch, so the sketch isn't flattened into plain lines.
- 16 new automated tests. Four of them click the new tools on the drawn screen as a person would.
## 0.9.5 (2026-12-03)

One fix; nothing new to learn.

- **The practice laser runs at true laser speed.** It used to run one move, then wait for BurnCraft's next look before starting the next, so long picture jobs took about 2.5 times longer than on the real Phecda. It now takes up to 15 moves ahead and runs them back to back, as the Phecda's controller does, so its times and progress match the real laser. Pause still stops it where it is.
- **Tested for memory leaks at real speed:** an 823,549-line picture engrave ran for 99.5 minutes on the practice laser through the whole program, then 10 minutes idle. Memory ended lower than it started (80 MB at 10 minutes, 67 MB at the end) and Windows handles never changed.

## 0.9.4 (2026-12-03)

Fixes from a deep review of all the code; nothing new to learn.

**Safety and the laser**
- **Shapes never burn hotter than set:** Split onto Plates and the shape tools (weld, boolean, cut, offset, close, join, optimize, smooth, convert to bitmap, text on path) used to reset a shape's Power Scale to 100%. They now keep it (the lowest one when shapes are combined), and Cut Order Priority too.
- **Rotary jobs keep their speed along the material:** each move gets the speed that gives the layer's speed on the surface, and a layer too fast for the rotary is refused with the speed to use. The job checker now also catches any burn slower than its layer.
- **M5 (laser off) is never blocked** after the 100% value ($30) is lowered.
- **Console and macros** cannot send lines while a job runs (they would have mixed into its end). A setting written by hand is read back, and a moved zero point (G92, G10, G54 to G59) must be reported again before a job may start. After a laser restart, lines still waiting are dropped.
- **Run G-code** files now run like jobs (progress, finish position, STOP). Files that jog, change settings, move the zero point (G92, G10, G55 to G59) or use inverse-time speeds (G93) are refused with the fix. Arcs (G2, G3) and inches (G20) are followed exactly, so the bed check sees where the laser really goes.
- **The finish move** happens only after a real burn finishes, not after a jog or console line.
- **Machine Settings** never writes the protected $30, $31 and $32 (a loaded settings file could hold them).
- **Device files** edited by hand or damaged cannot bring in an air code, rotary axis or size the windows never allow (an air code of 3 would be "laser on").
- **Frames trace what the job burns:** the rubber-band frame now follows Print and Cut alignment and rotary mirroring; both frames leave out layers with Output off.

**Design**
- **Lock** now stops every tool changing a shape, including the node editor, Trim, Add Tabs, Warp, Mask and Bake. Trim and Add Tabs never change shapes on hidden layers.
- **Text size** no longer changes with the SVG 72-DPI import setting.
- **Undo** keeps at most about 600 MB of earlier designs, so a huge trace cannot run the computer out of memory.

**Files**
- A DXF with blocks inside blocks, or an arc with a huge angle, no longer makes BurnCraft hang; "inf" and "NaN" numbers count as 0.
- An STL with many big overlapping triangles is outlined quickly.
- Auto-save also runs when the page on screen is empty but other pages hold work.

**Messages**
- About 45 more error messages say how to fix the problem.

## 0.9.3 (2026-12-02)

Fixes found by testing every on/off switch on screen; nothing new to learn.

- **Every tick box is now tested** by clicking it on the drawn screen and checking what it does (about 60 switches, 18 new tests), including the Start window's safety ticks: START BURNING stays greyed out until every one is ticked.
- **Console > Show all** now shows the laser's routine "ok" and status replies (newest first, in a short list of their own so they never push warnings out of the log). Before, there was nothing for it to show.
- **Tool trays > Fill holes:** unticked, holes in a tool (such as the eye of a ring spanner) now stay as islands in the pocket, made smaller by the clearance. Before, the tick changed nothing.
- **Offset and the arrays > Select Results:** unticked, the shapes you had selected stay selected (before, the new shapes were selected anyway). With Offset's "Delete the original shapes", Select Results and Group Results now always pick the new outlines.
- **Nesting:** Lock Inner Objects and Multipage are greyed out in Quick Nest, which cannot do them, with a note saying so.

## 0.9.2 (2026-12-02)

- **Windows stays awake during jobs:** while a job runs (or the laser may be on), BurnCraft asks Windows not to sleep, and lets it sleep again when the job ends or is stopped. This uses the small open-source keepawake library (MIT; one Windows call, checked before use). The Start window's sleep note is now a reminder only (closing a laptop lid or pressing Sleep can still stop a job) and no longer needs a tick.
- The project is now kept in git (version history), so every change can be seen and undone.
- 0.9.1 was built but never handed out; its changes are below and are all in 0.9.2.

## 0.9.1 (2026-12-02)

Fixes and checks for a fresh laser computer; nothing new to learn.

- **Windows sleep:** the Start window now warns, with the fix, when Windows is set to sleep (sleep would stop the USB link mid-job), and asks you to confirm before starting. Real laser only.
- **Starts on any Windows PC:** BurnCraft.exe no longer needs Microsoft's Visual C++ runtime (VCRUNTIME140.dll) to be installed.
- **Large designs are much faster to check:** a design with 2,400 shapes now takes 1.8 s instead of 31 s. The job checker gives exactly the same answers (a new test compares them).
- **Installer:** says which version it installs, says "Update from x to y", and warns before replacing a newer version with an older one. The uninstaller now only ever removes BurnCraft's own program folder.
- **Projects:** each project records the BurnCraft version that saved it. A project from a newer version is refused by name, with the fix, instead of being called damaged.
- **Find my laser:** when no USB device is found, it explains the CH340 USB driver most Phecda boards need.
- **Web Tools:** only https addresses are opened, as the message always said.
- **Save As Template:** names Windows cannot use as a file name (such as CON or NUL) are refused before saving.
- **New tests:** very large jobs (823,548 lines) sent to the practice laser with every line checked on arrival; template save and open; recent files; File List; web addresses; the project version stamp. Stage 11 checklist: new step 0 (installing, the "unknown publisher" warning, sleep and the USB driver).

## 0.9.0 (2026-12-02)

The first numbered version. Every feature is built and checked on the practice laser; the real laser is unlocked for the Stage 11 checks, which are still to do.

- Checked on the practice laser: 118 checks, each sending a job through the real sending code and checking what the laser received (`docs/OUTPUT-CHECKLIST.md`), including sub-layers, per-shape priority and power scale, tab cut power, picture scan angle, flood fill, ramped edges, device start and end scripts, Z and rotary jogging and the rotary test roll.
- Standard starting values: circular array 8 copies; copy along path 4 copies without rotation; offset 5 mm; resize slots old size 2 mm; trace speck size 2 and optimize 0.2; text welded; the laser returns to 0,0 after a job.
- Fixes found by reviewing common laser-program bugs: inch position reports from the laser, stray "ok" replies, a warning when the laser stops answering, Auto-Join now closes loops, DXF files with blank lines after the end load, a comma works as the decimal mark, and the Select commands skip hidden and locked shapes.
- Help > About shows the version, and no longer says the real laser is locked.

## Before 0.9.0

Builds up to 2026-12-02 all said 0.1.0. What each of them changed is in the log at the end of `PLAN.md`.
