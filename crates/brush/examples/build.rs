//! Builds a `.map` (with its side file, if there is one) into a `.glb`
//! that the engine plays, and reports what the build found:
//!
//! ```sh
//! cargo run --release -p brush --example build -- level.map textures out.glb
//! ```
//!
//! A face's texture `name` is read from `textures/name.png`, as `migrate
//! textures` writes them.

use std::path::Path;
use std::process::ExitCode;

use brush::Level;
use brush::build::{BuildOptions, build};
use scene::Image;

/// The side file's suffix in place of `.map`.
const EXTRAS_SUFFIX: &str = "extras.json";

fn run(map: &Path, textures: &Path, out: &Path) -> Result<(), String> {
    let text = std::fs::read_to_string(map).map_err(|e| format!("{}: {e}", map.display()))?;
    let extras = std::fs::read_to_string(map.with_extension(EXTRAS_SUFFIX)).ok();
    let level = Level::read(&text, extras.as_deref()).map_err(|e| e.to_string())?;
    let mut load = |name: &str| {
        let path = textures.join(format!("{name}.png"));
        let bytes = std::fs::read(path).ok()?;
        Image::from_png(Some(name.to_owned()), &bytes).ok()
    };
    let built = build(&level, &mut load, &BuildOptions::default());
    for warning in &built.warnings {
        eprintln!("warning: {warning}");
    }
    let c = built.counts;
    let triangles: usize = built
        .scene
        .meshes
        .iter()
        .flat_map(|m| &m.primitives)
        .map(scene::Primitive::triangle_count)
        .sum();
    eprintln!(
        "{} face parts drawn ({triangles} triangles), {} looking out of the level and {} sky faces left out, {} meshes, {} materials, {} lights, {} animations",
        c.drawn_parts,
        c.outward_parts,
        c.sky_faces,
        built.scene.meshes.len(),
        built.scene.materials.len(),
        built.scene.lights.len(),
        built.scene.animations.len()
    );
    if let Some(check) = &built.leak {
        match &check.leak {
            Some(leak) => {
                let path: Vec<String> = leak
                    .path
                    .iter()
                    .map(|p| format!("({:.0} {:.0} {:.0})", p[0], p[1], p[2]))
                    .collect();
                eprintln!("leak from entity {}: {}", leak.entity, path.join(" → "));
            }
            None => eprintln!("no leak ({} unit cubes)", check.cell),
        }
        if !check.outside.is_empty() {
            eprintln!("{} entities sit outside all brushes", check.outside.len());
        }
        if !check.in_walls.is_empty() {
            eprintln!("{} entities sit inside walls", check.in_walls.len());
        }
    }
    let bytes = built
        .scene
        .to_glb("exodus3d brush build example")
        .map_err(|e| e.to_string())?;
    std::fs::write(out, bytes).map_err(|e| format!("{}: {e}", out.display()))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [map, textures, out] = args.as_slice() else {
        eprintln!("usage: build <level.map> <textures folder> <out.glb>");
        return ExitCode::FAILURE;
    };
    match run(Path::new(map), Path::new(textures), Path::new(out)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
