//! Loads `.glb` files and prints what the scene crate reads from them:
//!
//! ```text
//! cargo run -p scene --example inspect -- <folder> <file.glb>...
//! ```
//!
//! File paths are relative to the folder.

#![expect(clippy::print_stdout, reason = "this example reports to the terminal")]

use assets::{AssetPath, DiskSource};
use scene::{Level, Pose};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let folder = args.next().ok_or("usage: inspect <folder> <file.glb>...")?;
    let source = DiskSource::new(folder);
    for file in args {
        let path = AssetPath::new(&file)?;
        let level = pollster::block_on(scene::load_level(&source, &path))?;
        report(&file, &level);
    }
    Ok(())
}

fn report(file: &str, level: &Level) {
    let scene = &level.scene;
    let triangles: usize = scene
        .meshes
        .iter()
        .flat_map(|m| &m.primitives)
        .map(scene::Primitive::triangle_count)
        .sum();
    let pixels: u64 = scene
        .images
        .iter()
        .map(|i| u64::from(i.width) * u64::from(i.height))
        .sum();
    println!("{file}");
    println!(
        "  {} nodes, {} meshes, {triangles} triangles, {} materials, {} images ({pixels} pixels)",
        scene.nodes.len(),
        scene.meshes.len(),
        scene.materials.len(),
        scene.images.len(),
    );
    println!(
        "  {} placed lights, {} skins, {} animations",
        scene.placed_lights().len(),
        scene.skins.len(),
        scene.animations.len()
    );
    if let Some((lo, hi)) = scene.bounds() {
        println!("  bounds {lo:.2} to {hi:.2}");
    }
    for animation in &scene.animations {
        let mut pose = Pose::rest(scene);
        pose.apply(animation, animation.end, 1.0);
        println!(
            "  animation {:?}: {:.2} to {:.2} s, {} channels, looped {}",
            animation.name.as_deref().unwrap_or(""),
            animation.start,
            animation.end,
            animation.channels.len(),
            animation.looped()
        );
    }
    if level.entities.is_empty() {
        return;
    }
    println!(
        "  {} models, {} moving",
        level.models.len(),
        level.moving_models().count()
    );
    let classes: Vec<String> = level
        .entities
        .class_names()
        .map(|c| format!("{c}: {}", level.entities.of_class(c).count()))
        .collect();
    println!("  entities: {}", classes.join(", "));
    for door in level.entities.of_class("Door") {
        let e = &level.entities;
        let model = e.model(door, "Model").and_then(|m| level.model(m));
        println!(
            "  door {:?} at {:?}: model {:?}, motion {:?}",
            e.get(door).and_then(|d| d.name.as_deref()),
            e.position(door, "Origin"),
            model.and_then(|m| m.name.as_deref()),
            model.and_then(|m| m.animation),
        );
    }
}
