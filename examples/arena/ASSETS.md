# Assets of the arena game

Every asset of the game is made by its own code each time it starts. No
file is loaded, and nothing comes from GTest, Genesis3D or any other game.
All of it is under the repository's MIT licence.

| Asset | Made by | What it is |
| --- | --- | --- |
| Test level | `src/level/layout.rs`, `src/level/mod.rs` | A hall with four pillars and a dais, a sliding door, a taller room with a ledge and a lift. Boxes, lights and entities placed by hand in code |
| Floor texture | `src/level/textures.rs`, `floor` | Grey stone tiles with dark joints, drawn from a pattern and noise |
| Wall texture | `src/level/textures.rs`, `wall` | Red-brown bricks in a running bond |
| Ceiling texture | `src/level/textures.rs`, `ceiling` | Dark panels with light seams |
| Door texture | `src/level/textures.rs`, `door` | Yellow and black warning stripes in a frame |
| Metal texture | `src/level/textures.rs`, `metal` | A steel plate with raised dots (lift, dais, ledge) |
| Crystal model | `src/crystals.rs`, `crystal_scene` | An eight-sided double pyramid with a glowing material |
| Door sound | `src/sounds.rs`, `hum` | A 70 Hz buzzing hum with hiss, 1 s |
| Lift sound | `src/sounds.rs`, `hum` | A hum rising from 50 to 80 Hz, 1.6 s |
| Crystal sound | `src/sounds.rs`, `chime` | Two decaying bell tones a fifth apart |
| Round-won sound | `src/sounds.rs`, `fanfare` | A rising major arpeggio of four notes |

The text overlay uses the engine's built-in bitmap font (`render`, from the
public-domain `font8x8` crate).
