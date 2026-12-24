# Engine requirements

Status: complete for what the sample game and the shipped data need.

This document lists what an engine must **do**, seen from outside, so that games and levels made for Genesis3D 1.x work. It covers behaviour only. File layouts are in `FORMAT_SPEC.md`, and editor behaviour is in `EDITOR_WORKFLOWS.md`. It does not prescribe how the engine is structured or programmed, and it uses no names from the original program.

The requirements come from what the sample game uses and what the sample files contain. Each one is marked:

- **[V]** checked against the sample files;
- **[U]** not checked on a file, only stated;
- **[G]** game behaviour that a game must be able to build on top of the engine, not something the engine itself must do.

Coordinates: right-handed, Y up, units as in `FORMAT_SPEC.md`. Angles are in radians.

---

## 1. Loading

| # | Requirement | |
|---|---|---|
| 1.1 | Open the virtual-file containers (`FORMAT_SPEC.md` section 2) as read-only folders, and plain folders the same way, so that a game can load every asset by a relative path with `\` or `/` separators, in any letter case. | [V] |
| 1.2 | Load a compiled level, its embedded textures, lightmaps, visibility data, models, model motions and entities (section 4). | [V] |
| 1.3 | Load actor definitions with their bodies, motions and materials (section 5). | [V] |
| 1.4 | Load 8-bit and 24-bit BMP images and the texture format, including their mip levels (section 3). | [V] |
| 1.5 | Load PCM `.wav` sounds: 8 or 16 bit, mono or stereo, 11 025 or 22 050 Hz. | [V] |
| 1.6 | Load another level while running, and release the previous one, without restarting the program. | [U] |

## 2. Entities

| # | Requirement | |
|---|---|---|
| 2.1 | Expose every entity of a level grouped by class name, so that a game can walk through all entities of one class. | [U] |
| 2.2 | Give typed access to each field: integer, float, colour, point, string, boolean, model reference and entity reference, as declared in the level's type definitions (`FORMAT_SPEC.md` 4.17 and 7.2). A reference field must resolve to the model or entity it names. Empty or missing references resolve to "none". | [V] |
| 2.3 | Let a game attach its own data to an entity and find it again. | [G] |
| 2.4 | Read every entity's name (the `%name%` field). | [V] |
| 2.5 | Create static fog spheres from the fog entities in the level itself (class "FogLight", section 4.17 of the format spec): origin, colour, brightness and radius. The fog thickens with the length of the view ray inside the sphere, scaled by brightness ÷ radius, and tints what is seen through it towards the colour. | [U] |

## 3. World geometry and collision

| # | Requirement | |
|---|---|---|
| 3.1 | **Box sweep.** Move an axis-aligned box (given as minimum and maximum offsets from a point) along a straight segment through the level, and report the first contact: the contact point, the surface plane, the fraction of the move done, and what was hit: world, a model (which one) or an actor (which one). Optionally ignore models, ignore actors, or filter actors by a game-supplied test. | [U] |
| 3.2 | **Ray test.** The same with a zero-size box. | [U] |
| 3.3 | **Contents query.** Report the combined content flags (solid, window, empty, user flags such as "Water" and "Lava") of the leaves that a box overlaps, and any actor overlapping the box. | [U] |
| 3.4 | **Content filtering.** A sweep can be limited to content flags. "Cannot occupy" means solid, clip and window brushes block, water and empty do not. A separate "solid and clip only" setting is used for sound obstruction. | [U] |
| 3.5 | **Moving models.** Models (moving brush groups) collide at their current position and rotation, so a sweep against a door that has moved gives the moved door. | [U] |
| 3.6 | **Visibility.** Find the leaf containing a point, and answer whether one leaf can potentially see another, using the level's visibility data. This is used for culling, for sound (5.3) and for AI line-of-sight shortcuts. | [V] data; [U] use |
| 3.7 | Slide and step movement (walking characters slide along walls and climb low steps) is built by the game from repeated box sweeps. The engine needs only 3.1–3.3. | [G] |

## 4. Models and motions

| # | Requirement | |
|---|---|---|
| 4.1 | Place each model at a transform set by the game. Its geometry, lightmaps and collision move with it. | [U] |
| 4.2 | Read a model's motion (from the level file): the paths, their start and end times, and the transform at any time between them, interpolated. | [V] data |
| 4.3 | Rotation of a model happens about its origin (the "ModelOrigin" point stored in the level). | [V] |
| 4.4 | Moving a model through something solid: the game decides (block, push or ignore). The engine reports which actors a model's move would hit. | [U] |
| 4.5 | Let a game attach its own data to a model, and find the model's data again from a collision result. | [G] |

## 5. Sound

| # | Requirement | |
|---|---|---|
| 5.1 | Play a loaded sound once or looping, with volume (0–1), pan (−1 left … +1 right) and playback rate (1 = normal). Change these while it plays, and stop it. | [U] |
| 5.2 | Many sounds at once, with a master volume and a mute option. | [U] |
| 5.3 | **Positional helper.** From a listener transform and a sound position, compute volume, pan and rate. Volume is 1 within a minimum distance *m* and falls by 0.1 for every further *m*, until it is 0 beyond 10 × *m*. If the straight line is blocked by solid or clip geometry, the distance counts 1.5 times. If the listener's leaf cannot potentially see the sound's leaf, the volume is 0. Pan is 0.1 × the sine of the sound's horizontal angle relative to the view direction. Rate is 1 + speed ÷ 331. | [U] |

## 6. Actors (animated characters)

| # | Requirement | |
|---|---|---|
| 6.1 | Create any number of instances of an actor definition. Each has its own transform, scale (separate per axis), and pose. | [U] |
| 6.2 | Pose an instance from one motion at a time, or from two motions blended by a weight. Motions loop or stop at the end as the game chooses. Time can run backwards. | [U] |
| 6.3 | Report a motion's start and end times, and look up motions by name (for example "Run", "Die"). | [V] names |
| 6.4 | Override or add to a single bone's transform (named bones; for example turn a turret's top bone separately), and read a bone's world transform. | [U] |
| 6.5 | Each instance has a collision box (an axis-aligned box relative to its origin) for world sweeps (3.1) and a separate box for render culling. | [U] |
| 6.6 | Instances can be flagged: drawn normally, drawn **only in mirrors** (a first-person player's own body), or not drawn; collidable or not. | [U] |
| 6.7 | Per-instance lighting from the static lightmaps below it, from dynamic lights, and from an optional fill light and ambient colour. | [U] |
| 6.8 | An optional blob shadow on the floor below an actor, drawn with a given bitmap. | [U] |
| 6.9 | Materials can be changed per instance. | [U] |

## 7. Rendering

| # | Requirement | |
|---|---|---|
| 7.1 | Draw the level from a camera transform into a rectangle of the window. | [U] |
| 7.2 | **Field of view.** The camera takes a zoom value *z*. The projection scale is (the larger of window width and height) ÷ *z* pixels per unit of view-space slope, the same horizontally and vertically. So *z* = 2 gives a 90° field of view across the wider window dimension; larger values widen the view. | [U] |
| 7.3 | **Lightmaps** (format section 4.12) multiply the base textures. Up to four light styles can be layered on one face. Style 0 is constant at full strength. Styles 1–10 play the game's letter pattern for that style, **one letter per rendered frame**, with brightness (letter − 'a' + 1) ÷ 27 of the stored light. Style 11 is a special "wavy" style that ignores its pattern and moves the light in a wave. Up to 12 styles exist, and a game can replace each style's pattern. | [U] |
| 7.4 | **Dynamic lights**: up to 32 point lights with position, colour and radius, changeable every frame. They light world surfaces and actors within the radius and fade towards the radius. They can be flagged to cast no light on the world. | [U] |
| 7.5 | **Content-driven faces** as stored in the level: mirrors reflect the scene, including actors flagged for mirrors; transparent and translucent faces are blended by their opacity; "wavy" faces move; sky faces show the sky box (format sections 4 and 6). | [V] flags; [U] look |
| 7.6 | **Sprites**: camera-facing quads at a world position with a bitmap, size, rotation and colour, optionally with an alpha mask. Used for projectiles, explosions, particles, smoke and coronas. | [U] |
| 7.7 | **Polygons**: textured, coloured world-space polygons (triangles, quads or strips) with additive or alpha blending, used for electric bolts and beam effects. | [U] |
| 7.8 | **Coronas**: a game must be able to test whether a point is visible from the camera (not hidden by world geometry) to fade sprites in and out. | [G] using 3.2 |
| 7.9 | **Distance fog**: an optional global fog colour, with start and end distances; beyond the end distance everything is the fog colour. | [U] |
| 7.10 | **Far clip**: an optional far clipping distance, beyond which nothing is drawn (the background must then be cleared each frame). | [U] |
| 7.11 | **Gamma**: an adjustable brightness correction applied to the whole display. | [U] |
| 7.12 | **2D overlay**: draw bitmaps (with or without colour-key or alpha) at pixel positions on top of the 3D view, and draw text with a bitmap font. Used for the status bar, menus, console, cross-hair. | [U] |
| 7.13 | **Colour-plus-alpha bitmaps**: combine an 8- or 24-bit colour BMP with a second greyscale BMP of the same size, used as the alpha channel. The sample data names the mask `A_<name>.Bmp` beside `<name>.Bmp`; the pairing convention belongs to the game. | [V] files exist; [G] naming |
| 7.14 | **Procedural textures**: replace a level texture's pixels and palette every frame with game-computed content (fire, smoke, water, plasma, particles, electric effects, bump mapping). The texture keeps its size and mip levels. | [U] |
| 7.15 | **Screenshot**: save the current frame to a BMP file. | [U] |
| 7.16 | Choice of display driver and screen mode, windowed or full screen; at least 320 × 240 and 640 × 480. | [U] |

## 8. Physics

The sample game simulates rigid bodies itself. A complete engine must offer the following, because the levels contain these entities (format section 4.17) and the original engine also offered rigid-body physics.

| # | Requirement | |
|---|---|---|
| 8.1 | Rigid bodies made from a brush model, with mass, centre of mass at the model origin, gravity on or off, response to forces on or off, and linear and angular damping (0–1 per step). | [U] |
| 8.2 | Apply a force at a world point of a body; it produces both push and spin. | [U] |
| 8.3 | Joints between two bodies, or one body and the world. **Fixed**: the joint point stays at a fixed world position. **Ball**: the joint points of both bodies stay together, rotation free. **Point on path**: a body's point stays on a path. **Point on surface**: a body's point stays on a surface. Each has an assembly rate (0.01–1) at which joint errors are corrected per step. | [U] |
| 8.4 | Groups of bodies and joints simulated together as one system; each system can have its own world-to-physics scale factor. | [U] |
| 8.5 | After each step, the game reads the body transforms and applies them to the models (4.1). | [G] |

## 9. Time and input

| # | Requirement | |
|---|---|---|
| 9.1 | A high-resolution clock and the time since the last frame. | [U] |
| 9.2 | Keyboard state and key events for all keys, mouse buttons, and mouse position relative to the window; ability to move the pointer to the window centre and hide it (for mouse look). | [U] |

## 10. Networking and demos

A game in the style of the sample game needs these; they are not part of the file formats.

| # | Requirement | |
|---|---|---|
| 10.1 | A client/server session over TCP/IP: create a session, join by address or find sessions on the local network, send and receive messages between server and clients, and detect connects and disconnects. A local game runs the same server and client in one program without a network. | [U] |
| 10.2 | **Demo recording**: write the messages a client receives, with their sizes, to a file; **playback** feeds them back as if from a server (format section 7.4). | [V] file layout |

## 11. Debug and error reporting

| # | Requirement | |
|---|---|---|
| 11.1 | A log of errors with a short description, which the game can show when loading fails. | [U] |
| 11.2 | Frame statistics (frame rate, polygons drawn) the game can show. | [U] |
| 11.3 | Optionally draw debug information over the view. | [U] |
