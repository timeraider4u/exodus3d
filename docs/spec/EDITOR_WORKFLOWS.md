# Genesis3D 1.x tools: what the user sees and does

Status: complete for the tools found in the repositories.

This document describes the behaviour of the original Windows tools as a user meets them: the level editor, the level compiler and previewer, the texture packer, the actor build tool and the actor viewer. It is written from reading the tools' programs and user-interface definitions. The tools were not run, so **every statement here is unverified** unless it says otherwise. Menu and button names are given as the user sees them. The descriptions are in my own words; no help text or artwork is copied.

The file formats mentioned are specified in `FORMAT_SPEC.md`. Section numbers like "6.5" refer to that document.

---

## 1. Level editor

The level editor was called "GEdit". The RealityFactory variant is called "rfEdit" (section 1.14). It edits one level per window, saved as an editable level (`.3dt`, section 6). Several levels can be open at once in separate windows.

### 1.1 Main window

- **Four views per level window**: three flat views and one 3D view.
  - The flat views are **Top** (looking down the vertical axis), **Front** and **Side** (looking along the two horizontal axes). They show brushes as outlines over a grid.
  - The 3D view shows the level through a movable camera, either as **3D Wireframe** or as **Texture View** (textured and lit by a quick preview build).
  - Any pane can be switched to any of these types from the View menu.
- **Toolbars**: a main tool bar, a **mode bar** (the current mode and tool) and a **group bar** (a drop-down list of brush groups; the chosen group is the current group).
- **Command panel**, docked at the side, with six tabs (1.9):
  - **Template**: new brushes, entities and prefab objects.
  - **Textures**: the texture browser.
  - **Groups**.
  - **Console**: messages from the compiler and the editor.
  - **Models**: moving brush models and their animation.
  - **Sky**.
- **Status bar** with hints and coordinates.
- Each pane in the View menu can be shown or hidden. F6 and Shift+F6 move between the panes.

### 1.2 Modes and adjustment

Exactly one **mode** is active. The menu letter is the keyboard shortcut.

| Mode | Key | What the mouse does |
|---|---|---|
| Camera | C | Moves the view (1.3) |
| Selection | A | Selects brushes, faces and entities, and changes them with the current tool |
| Template | T | Places and shapes the **template**: a new brush or entity that is not yet part of the level |

Within Selection and Template mode, one **tool** is active:

| Tool | Key | Left button drag | Right button drag |
|---|---|---|---|
| Move/Rotate | M | Moves the selection in the view's plane | Rotates the selection about the axis that points out of the view. With exactly one entity selected: plain drag changes its angle, Shift+drag its cone angle (arc), Ctrl+drag its radius. |
| Scale | L | Resizes the selection. The side or corner that moves depends on where the drag starts in relation to the selection's box (inside an edge band = that side, a corner region = two sides). | — |
| Shear | R | Slants the selection. Only the edges work as handles; the corners do nothing. | — |

There are two **adjustment modes**: **Brush Adjustment** (whole brushes are selected and changed) and **Face Adjustment** (single faces are selected, for texturing). Page Down switches between them.

Over the flat views the mouse pointer changes to show which side a scale or shear drag will move. Over the 3D view, holding Shift shows an eyedropper pointer (1.4).

### 1.3 Moving the view

- **Holding the space bar** turns any drag into a view movement, in every mode. Camera mode does the same without the space bar.
- **3D view**:
  - left drag moves forward and back (vertical mouse movement) and turns left and right (horizontal mouse movement);
  - right drag looks around (turns and tilts);
  - dragging with both buttons slides sideways and up and down.
  - When the camera is upside down, the turning direction is reversed so that it still follows the mouse.
- **Flat views**: left drag scrolls the view, and right drag zooms (moving the mouse up zooms in). The `+` and `-` keys on the number pad zoom in and out. The grid's density changes with the zoom.
- The 3D view's camera position is saved in the level as a special Camera entity. It is not compiled (6.15).
- Ctrl+R centres the views on the selection.

### 1.4 Selecting

- **Click in a flat view**: selects the nearest brush or entity under the pointer. Without Ctrl, everything else is deselected first. With Ctrl, the item is added to the selection, or removed if it was already selected.
- **Drag a rectangle in a flat view** (Selection mode, Brush Adjustment, no tool active): selects the brushes and entities inside the rectangle, again adding to the selection only with Ctrl. A drag only starts after the mouse has moved a few pixels.
- **Click in the 3D view**: selects the brush (Brush Adjustment) or the single face (Face Adjustment) hit by the ray from the pointer. An entity is chosen instead when it is closer than the brush.
- **Shift+click in the 3D view**: takes the texture of the face under the pointer as the current texture (eyedropper).
- **Ctrl+A** selects all, **Ctrl+D** deselects all.
- **Right arrow / Left arrow** select the next or previous brush (or face, in Face Adjustment) in the level's brush order.
- **N** (Make Newest) puts the selected brush last in the brush order. Order matters, because a cut brush only cuts brushes before it (6.6).
- The **Show** menu limits what is drawn and selectable: the current group, the visible groups, or all brushes. Clip, hint and detail brushes can each be shown or hidden.

### 1.5 Changing brushes

- **Move**: Move/Rotate tool, left drag. When the button is released, the selection snaps to the grid (1.6).
- **Copy by dragging**: in Selection mode with no tool active, Shift+left drag makes a copy of the selection and moves the copy. The original stays.
- **Rotate**: Move/Rotate tool, right drag. **Rotate 90** in the Brush menu turns the selection a quarter turn.
- **Scale** and **Shear**: see 1.2. When the button is released, a scaled side snaps to the nearest grid line.
- **Axis lock**: X, Y and Z switch a lock on and off for each axis. A locked axis does not change while moving, scaling or shearing.
- **Delete** removes the selection.
- **Cut, copy and paste** (Ctrl+X, Ctrl+C, Ctrl+V) work on the selected brushes and entities.
- **Undo** (Ctrl+Z) and **Redo** (Ctrl+Y) cover moves, rotations, scaling, shearing and other changes.
- **Brush Attributes** (Brush menu, or a double click) shows:
  - the brush name;
  - one type: Solid, Clip, Empty, Window, Hint or Cut (Subtract);
  - the options Hollow with a hull thickness, Wavy, Detail, Area, Flocking and Sheet;
  - a list of the user **contents** names (Water, Lava, …) defined in the entity definition files (section 7.2), which can be ticked.
  
  The flags are those of 6.5.
- **Reset Brush** restores the brush's texture mapping to the defaults.
- **Scale World** resizes the whole level by a factor. **Texture Scale** sets the texture scale of all selected faces.
- **Show Brush** centres the view on the current brush.

### 1.6 Grid and snapping

- **Snap To Grid** (Options menu) switches snapping on and off.
- **Grid Settings**:
  - grid snap of 1, 2, 4, 8, 16 or 32 units (shown to the user as "texels"; one texel is one world unit at texture scale 1);
  - a rotation snap of 15, 30, 45, 60 or 90 degrees, or a typed value;
  - an option to snap rotations as well.
- **Moving snaps the selection's box, not its origin.** After a move along an axis, the box's lower or upper side, whichever is closer to a grid line, is moved onto that grid line. Axes along which the selection did not move are not snapped. Without snapping, positions are rounded to whole units.
- The grid colours (background, grid lines, snap grid lines) are set in Preferences and stored in the editor settings (7.7).

### 1.7 Making new brushes (templates)

- **Template mode** (T) shows a template brush in the views. It can be moved, rotated, scaled and sheared like a selection. **Enter** (Add Template) adds a copy of it to the level, in the current group. The template stays, so more copies can be added.
- **New Brush** (Tools menu) and the buttons on the **Template** tab open a shape generator for each primitive. Each generator has a **Defaults** button and the choice of **Solid**, **Hollow** (with a wall thickness) and **Cut Brush**.

| Shape | Settings |
|---|---|
| Cube (box) | Top size X and Z, bottom size X and Z (so it can taper), height Y, wall thickness; optionally a sheet |
| Cylinder | Top and bottom size X and Z, with offsets (so it can be slanted); height; number of stripes (sides); wall thickness; a "ring" style with a slope length |
| Cone | Width, height, number of vertical strips; styles solid, hollow or funnel |
| Spheroid | Radius, number of horizontal and vertical stripes, wall thickness |
| Staircase | Height, width, length and number of steps; can make a ramp instead of steps |
| Arch | Start and end angle, thickness, width, number of cross sections; solid, hollow or ring |

The last values used for each shape are saved in the level (6.12a).

- **Hollow** makes a group brush: an outer shell and an inner cut (6.6). **Cut Brush** makes a subtracting brush.

### 1.8 Texturing

- The **Textures** tab lists the textures of the level's texture library (6.3) with a preview. **Apply** gives the selected texture to the selected brushes or faces. Shift+click in the 3D view picks a texture up (1.4).
- **Face Attributes** (for the selected faces):
  - the flags Mirror, Sky, Texture Lock, Full Bright, Gouraud, Flat, Light (with intensity) and Transparent (with a transparency value);
  - texture offset X and Y;
  - draw scale X and Y;
  - lightmap scale X and Y;
  - angle;
  - mip-map bias;
  - reflectivity scale;
  - Flip Vertical and Flip Horizontal (which negate a scale);
  - Defaults.

  The values are those of 6.6a.
- **Reset Face** restores the default mapping of a face.
- Textures are projected along the axis the face is most nearly facing (6.6a), so they line up across neighbouring faces without manual work. Texture Lock (a newer feature) makes the texture follow the brush when it moves.

### 1.9 Groups, models and the sky

- **Groups** organise brushes and entities for the designer; they do not change the compiled level.
  - The **Groups** tab can add the selection to the current group, remove it, create a new group and delete one. It can also select or deselect all members of a group.
  - Each group has a colour, a **Visible** switch and a **Lock** switch (locked groups cannot be changed).
  - The group bar selects the current group, which receives new brushes.
- **Models** are sets of brushes that move together in the game (doors, platforms). The **Models** tab offers:
  - **Add Model**: makes a model of the selected brushes and asks for a unique name. Brushes that already belong to another model are moved to the new one after a warning.
  - **Delete Model**, **Add Brushes**, **Remove Brushes**, **Select** and **Deselect** (the model's brushes), and **Clone Model**.
  - **Set Origin** and **Lock Origin**: the point the model rotates about.
  - **Animate**: selects the model's brushes and starts recording. The designer moves and rotates them to the next position and presses **Stop Animating**. The editor then asks for the key time in seconds. The time must be greater than 0. If a key with that time already exists, the editor asks whether to replace it. The new key is added to the model's motion (6.8).
  - A key list shows keys as time stamps and events as a time plus text. Choosing a key shows the model at that key. **Delete Key**, **Add Event** (time and text) and **Delete Event** edit the list. Some buttons (playback controls, editing an existing event) exist but are disabled.
  - **Locked** prevents changes to the model.
- **Sky** tab: a texture for each of the six sides (Left, Right, Top, Bottom, Front, Back), each with an on/off switch; a rotation axis X Y Z; a rotation speed in degrees per second; a texture scale. These are saved in the level (6.10).

### 1.10 Entities

- **Placing**: on the Template tab, choose an entity class from the drop-down list of classes (from the entity definition files, 7.2). In Template mode the entity appears as a template. Clicking in the 3D view places it on the surface under the pointer; **Enter** adds it at the template position. **Place Light** (Entities menu) adds a light directly.
- **Entity Editor** (Entities menu): a property list for the selected entities. Each field of the class is edited according to its type:
  - numbers;
  - points, with separate X, Y and Z boxes;
  - colours, with a colour picker;
  - yes/no switches;
  - references to another entity, chosen from the entities of that class;
  - references to a model, chosen from the models.
  
  Only fields marked as published in the definition files are shown. Default values come from the definitions.
- **Copy Current** duplicates the selected entity.
- Entities are drawn as small icons. The icon for each class is named in the definition files. Selected lights and spot lights show their radius and cone.
- **Show** toggles drawing of all entities. **Visibility** lets the designer hide entities by class (6.12).

### 1.11 Prefab objects

- **New Lib Object** (Brush menu) saves the selected brushes and entities as a prefab object. The editor asks for a name and saves the object as an editable level file (`.3dt`) in the objects folder (7.7). If the name exists, it asks whether to replace the file.
- On the Template tab, an object from the objects folder can be chosen and placed into the level. Its brushes and entities are added at the chosen position.
- **File > Import** adds the contents of another level file to the current level in the same way.

### 1.12 Building and previewing

- **Quick build for the textured view**: the Texture View shows the level after a fast internal build, without lighting from the compiler. With **Auto Rebuild BSP** on, the editor rebuilds it after changes; otherwise **Build Quick BSP** rebuilds it on request.
- **Compile** opens the **Compile Manager**:
  - the compiler input file name (default: the level's name with `.map`), with Browse;
  - **Entities Only**: update only the entity data of an existing compiled level, without rebuilding geometry;
  - **Suppress Hidden Brushes**: leave out brushes hidden in the editor;
  - **Vis Detail Brushes**: treat detail brushes as normal brushes for visibility;
  - **BSP** stage, with options Verbose and Entity Verbose;
  - **Vis** stage, with options Full Vis and Verbose;
  - **Light** stage, with options Radiosity, Extra Samples, Fast Patch, Light Scale, Reflect Scale, Bounce Limit, Patch Size and a default light level (R G B);
  - **Preview**: start the previewer when the compile succeeds.
  
  These settings are saved in the level (6.11).
- **What happens on compile**:
  1. The editor writes the compiler input file (7.1).
  2. It runs the stages in order in the background: geometry build, visibility, lighting. The result is a compiled level with the same name and `.bsp`.
  3. Progress and messages appear on the **Console** tab. A compile can be cancelled.
- **Leaks**: if the level is not sealed (the outside can be reached from an entity), the geometry stage writes a **leak file** (below) with the path from the entity to the outside. It is always named `Test.Pnt` and lands in the compiler's working folder, not next to the level. **File > Open** accepts `.pnt` files. **View > Leak Finder** then draws that path as a line through the views, so the designer can find the hole.
- **Preview**:
  1. The editor copies the compiled level into a `levels` folder next to the previewer program (the preview path in the editor settings, 7.7). It also copies a motion file of the same name with `.mot` when one exists; otherwise it removes an old one there.
  2. It starts the previewer with the arguments `-map` *levelname*.
  
  For GTest, the preview path points to the game itself.

**Leak file (`.pnt`).** Binary, little-endian. The 4 bytes `LEAK`, then a point count (i32), then that many points of 3 × f32. The first point is the position of the entity from which the outside was reached. The rest are points along the path, through the middle of each opening passed, ending outside. The editor draws a line through the points in order; with only one point, it draws a line from that point to the origin. No sample exists. [U]

### 1.13 Files and settings

- **File menu**: New, Open, Close, Save, Save As, Import, recent files, Exit. Open accepts three kinds of file: levels (`.3dt`), leak files (`.pnt`, 1.12), and **text maps** (`.map`) in the style of editors for older games of the Quake II era. A text map is not opened as a new level; its brushes are added to the current level:
  - each brush is a list of faces, each face given by three points on its plane, a texture name, X and Y offset, rotation and X and Y scale, optionally followed by contents, surface flags and a value;
  - the file's second and third coordinates are swapped, because in the file the third axis points up and in the editor the second does;
  - contents map to brush flags: solid → Solid, window → Window, water → Wavy and Translucent, the two clip kinds → Clip, detail → Detail, translucent → Translucent;
  - the surface flags light and sky map to the face flags Light and Sky.
  
  The binary compiler input file (7.1) cannot be opened.
- **Level Options**: draw scale, lightmap scale (6.12), the texture library and the folder of entity definition files for this level.
- **Preferences**: grid colours and **Paths**: texture library name, texture library search path, preview program, entity definition folders and prefab objects folder (7.7).

### 1.14 Shortcut summary

| Key | Action |
|---|---|
| Ctrl+N, Ctrl+O, Ctrl+S | New, open, save |
| Ctrl+Z, Ctrl+Y | Undo, redo |
| Ctrl+X, Ctrl+C, Ctrl+V | Cut, copy, paste |
| Delete | Delete selection |
| Ctrl+A, Ctrl+D | Select all, deselect all |
| Ctrl+R | Centre views on selection |
| C, A, T | Camera, Selection, Template mode |
| M, L, R | Move/Rotate, Scale, Shear tool |
| N | Make newest (move brush to end of order) |
| X, Y, Z | Lock axis X, Y, Z |
| Right / Left arrow | Next / previous brush or face |
| Page Down | Switch brush/face adjustment |
| Enter | Add template to level |
| Number pad + / − | Zoom in / out |
| Space (held) | Drag moves the view |
| Shift (held) | Copy while dragging (flat view); pick texture (3D view) |
| Ctrl (held) | Add to selection |
| F1, Shift+F1 | Help, context help |
| F6, Shift+F6 | Next / previous pane |

**RealityFactory variant (rfEdit).** It has the same workflows, plus:

- **Export** to the 1.32 level format (for the original editor) and to an Autodesk 3DS mesh file;
- a **Show > Actors** option, which draws the actors that entities refer to;
- **Autosave**;
- **Quick backup** (Ctrl+1) and **quick restore** (Ctrl+2).

It saves level versions 1.33 and 1.34 (6.14).

---

## 2. Level previewer

A small program that shows a compiled level, started by the editor's Preview step (or by hand) with `-map` *levelname*. It loads `levels/`*levelname*`.bsp` from its own folder. At start it asks for a video mode. The previewer itself is fixed at 640 × 480.

| Input | Action |
|---|---|
| Up / Down arrow | Move forward / back |
| Left / Right arrow | Turn; with Shift, step sideways |
| A / Z | Look up / down |
| Q | Rise slightly |
| Shift (held) | Pass through walls; otherwise movement is blocked by solid and clip brushes |
| V / Shift+V | Slower / faster (1–50 units per frame) |
| H | Head light on/off: a light that moves with the viewer |
| I / Shift+I | Head light weaker / stronger |
| R, G, B / with Shift | Head light colour component down / up (0–255) |
| F | Frame rate counter on/off |
| T | Statistics on/off |
| S | Screenshot to a bitmap file |
| Space | Re-centre the mouse cross-hair |
| F1 | Help text on/off |
| Escape | Quit |

Moving models play their motions, and dynamic lights are drawn with a glow sprite. [U]

---

## 3. Texture packer

A one-window program that builds texture libraries (`.txl`, section 3).

- **File > Open** (Ctrl+O) opens a library and lists its textures by name. **Save** (Ctrl+S) and **Save As** write it.
- **Adding textures**: drag image files from the file manager onto the window. Each file becomes one texture, named after the file without its extension. Only **8-bit palette images** are accepted. Other files produce an error message and are skipped.
- Choosing a texture in the list shows a preview and its size (width × height).
- The **Delete** key removes the selected texture.
- **Options > Extract all** writes every texture as a `.bmp` file named after it. **Extract selected** writes only the chosen one.
- On closing or opening another library with unsaved changes, the program asks whether to save.

---

## 4. Actor build tool ("Actor Studio")

This tool turns a mesh, its materials and its animations into an actor file (section 5). It works on a **project** (`.apj`, section 7.9).

- **File**: New (asks for a project name and folder), Open, Save, Exit.
- The project is shown as a set of tabbed pages:
  - **Target**: the output file and its format, binary or text.
  - **Body**: the mesh source file and its format: a modelling-program scene, an exported mesh (`.nfo`), a body file (`.bdy`) or an existing actor (`.act`).
  - **Materials**: extra materials to include. Each is a colour or a texture file and can be renamed, added, deleted or set to the default. Materials used by the mesh are included automatically.
  - **Motions**: a list of animations. Each has a name, a source file and format (modelling-program scene, exported keys `.key`, motion `.mot` or an actor), an **Optimize** switch with a level, and optionally the **bone** it applies to.
  - **Paths**: the materials folder and a temporary files folder. **Clean** and **Rebuild All** delete everything in the temporary folder, and the user is warned not to keep files there.
  - **Settings**: the actor viewer program, the modelling program, and the default motion optimisation (on/off and level).
- **Project > Build** (F7) rebuilds each output whose source files are newer than the output, or whose output is missing. **Rebuild All** builds everything. **Clean** removes the intermediate files. **Actor Summary** lists what the built actor contains.
- **Optimisation** removes keys that can be rebuilt by interpolation within a tolerance. A higher level means fewer keys and less accuracy.

---

## 5. Actor viewer

A program for looking at actors and testing their motions. At start it asks for a video mode.

- **File > Open** (Ctrl+O) loads an actor.
- **Mouse modes**: **Pan**, **Rotate** and **Zoom**, chosen with buttons; dragging in the picture then moves, turns or zooms the camera.
- **Fixed views**: Front, Back, Left, Right, Top, Bottom, and **Center** (frame the actor).
- **Motion** list: choose one of the actor's motions; **Loop** on/off.
- **Scale**, **Speed** and **Frame step** settings, each with a spin control.
- **Playback**: Play, Pause, Stop, go to start, step back a frame, step forward a frame, go to end, and a position slider showing the current time and the motion's length.
- **Blend** opens the **Motion Blender**. It holds a list of motions that are played together (add, remove, move up, move down). Each motion has a time offset, start and end time, time scale, and blend amounts at its start and end (percent). A test button plays the mix. This is how designers try out the blending of motions that the engine offers (see `ENGINE_REQUIREMENTS.md`).
- **Options**: **Save as front** stores the current viewing direction as the actor's front view. **Show Frame Rate** (E) toggles the frame counter.
- F1 shows help.

---

## 6. Gaps

- None of the tools was run, so screen layout, exact pointer behaviour and messages are not verified.
- How the shape generators compute their brushes (exact vertex positions) is not described. A new editor can generate its own shapes; the saved values are in 6.12a.
- The modelling-program exporter that writes `.nfo` and `.key` is not available.
- How the actor tool's optimisation chooses keys, beyond "within a tolerance", is not described.
