//! Walks a character through a converted level and reports what happens,
//! to check collision on real levels:
//!
//! ```text
//! cargo run --release -p physics --example walkcheck -- <folder> <level.glb> [seconds]
//! ```
//!
//! The walker starts at the level's first player start. It walks for the
//! given time (default 120 s) in a new direction every two seconds, with
//! every door and lift playing its motion in a loop. The report gives the
//! build time, the time per update and per box sweep, how often the walker
//! stood on the ground, and whether it ever left the level's bounds.

#![expect(clippy::print_stdout, reason = "this example reports to the terminal")]

use std::time::Instant;

use assets::{AssetPath, DiskSource};
use physics::glam::{Mat4, Vec3};
use physics::{Filter, Hit, Walker, WalkerSettings, World};
use scene::{Level, Pose};

const DT: f32 = 1.0 / 60.0;
/// Seconds walked when none are given.
const DEFAULT_SECONDS: f32 = 120.0;
/// Steps between turns of the random walk: two seconds.
const TURN_STEPS: usize = 120;
/// Walking speed and jump speed of the random walk, in metres per second.
const WALK_SPEED: f32 = 4.0;
/// See [`WALK_SPEED`].
const JUMP_SPEED: f32 = 4.0;
/// Animation samples per second when looking for a model's lowest and
/// highest place.
const SAMPLES_PER_SECOND: f32 = 30.0;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (folder, file, seconds) = match args.as_slice() {
        [f, l] => (f, l, DEFAULT_SECONDS),
        [f, l, s] => (f, l, s.parse::<f32>()?),
        _ => return Err("usage: walkcheck <folder> <level.glb> [seconds]".into()),
    };
    let source = DiskSource::new(folder);
    let level = pollster::block_on(scene::load_level(&source, &AssetPath::new(file)?))?;
    let clock = Instant::now();
    let mut world = World::from_level(&level)?;
    println!(
        "built in {:.0} ms, {} moving models",
        ms(clock),
        world.models().count()
    );
    let (lo, hi) = level.scene.bounds().ok_or("the level has no meshes")?;
    let start = level
        .player_start()
        .ok_or("the level has no player start")?;
    println!("bounds {lo:.2} to {hi:.2}, start {start:.2}");

    let settings = WalkerSettings::default();
    let mut walker = Walker::in_world(&mut world, settings, start);
    for _ in 0..120 {
        walker.update(&mut world, Vec3::ZERO, DT);
    }
    println!(
        "after 2 s standing: {:.3}, ground {:?}",
        walker.position,
        walker.ground().map(|g| g.hit)
    );

    random_walk(&level, &mut world, &mut walker, seconds, (lo, hi), start);
    time_sweeps(&world, start, settings);
    if let Some(actor) = walker.actor() {
        world.remove_actor(actor);
    }
    ride_lifts(&level, &mut world, settings);
    Ok(())
}

/// Walks for `seconds` in a new direction every two seconds, with every
/// door and lift playing its motion in a loop, and reports how it went.
/// A walker that leaves the box `bounds` goes back to `start`.
fn random_walk(
    level: &Level,
    world: &mut World,
    walker: &mut Walker,
    seconds: f32,
    (lo, hi): (Vec3, Vec3),
    start: Vec3,
) {
    let mut pose = Pose::rest(&level.scene);
    let mut random = 0x2545_f491_u32;
    let mut walk = Vec3::ZERO;
    let steps = (seconds / DT) as usize;
    let (mut grounded, mut on_models, mut escaped, mut stuck) = (0usize, 0usize, 0usize, 0usize);
    let mut segment_start = walker.position;
    let mut travelled = 0.0;
    let clock = Instant::now();
    for step in 0..steps {
        let time = step as f32 * DT;
        if step % TURN_STEPS == 0 {
            if step > 0 && walker.position.distance(segment_start) < 0.05 {
                stuck += 1;
            }
            segment_start = walker.position;
            random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let angle = (random >> 8) as f32 / (1u32 << 24) as f32 * std::f32::consts::TAU;
            walk = Vec3::new(angle.cos(), 0.0, angle.sin()) * WALK_SPEED;
            if random & 3 == 0 {
                walker.jump(JUMP_SPEED);
            }
        }
        for model in level.moving_models() {
            if let Some(animation) = model.animation.and_then(|a| level.scene.animations.get(a)) {
                pose.apply(animation, animation.wrap_time(time, true), 1.0);
            }
        }
        world.place_models(level, &pose.world_matrices(&level.scene, Mat4::IDENTITY));
        let before = walker.position;
        walker.update(world, walk, DT);
        travelled += walker.position.distance(before);
        grounded += usize::from(walker.on_ground());
        on_models += usize::from(matches!(
            walker.ground().map(|g| g.hit),
            Some(Hit::Model(_))
        ));
        let p = walker.position;
        if p.cmplt(lo - Vec3::ONE).any() || p.cmpgt(hi + Vec3::ONE).any() {
            escaped += 1;
            println!("left the level at {time:.2} s: {p:.2}; back to the start");
            walker.position = start;
            walker.velocity = Vec3::ZERO;
        }
    }
    let per_update = clock.elapsed().as_secs_f64() * 1e6 / steps.max(1) as f64;
    println!(
        "{seconds} s walked, {travelled:.1} m: {per_update:.0} µs per step (models placed and walker moved), \
         on ground {:.0}% (on models {:.0}%), {stuck} stuck two-second turns of {}, left the level {escaped} times",
        100.0 * grounded as f64 / steps.max(1) as f64,
        100.0 * on_models as f64 / steps.max(1) as f64,
        steps / TURN_STEPS,
    );
}

/// Times 10 000 box sweeps of 10 m from `start` in all directions.
fn time_sweeps(world: &World, start: Vec3, settings: WalkerSettings) {
    let clock = Instant::now();
    let mut hits = 0;
    let count = 10_000;
    for i in 0..count {
        let angle = i as f32 * 0.618_034 * std::f32::consts::TAU;
        let to = start + Vec3::new(angle.cos(), 0.1, angle.sin()) * 10.0;
        hits += usize::from(
            world
                .sweep_box(start, to, settings.min, settings.max, &Filter::default())
                .is_some(),
        );
    }
    let per_sweep = clock.elapsed().as_secs_f64() * 1e6 / f64::from(count);
    println!("{count} sweeps of 10 m: {per_sweep:.1} µs each, {hits} hit something");
}

/// Puts a walker on top of every model whose motion moves it mostly up or
/// down by more than a metre, plays the motion once, and reports how far
/// the walker went with it.
fn ride_lifts(level: &Level, world: &mut World, settings: WalkerSettings) {
    for model in level.moving_models() {
        let Some(animation) = model.animation.and_then(|a| level.scene.animations.get(a)) else {
            continue;
        };
        let place = |time: f32| {
            let mut pose = Pose::rest(&level.scene);
            pose.apply(animation, time, 1.0);
            pose.world_matrices(&level.scene, Mat4::IDENTITY)
        };
        let first = place(animation.start);
        let Some(a) = first.get(model.node).copied() else {
            continue;
        };
        let (peak, rise) = vertical_peak(animation, &place, model.node, a);
        if rise.y.abs() < 1.0 || Vec3::new(rise.x, 0.0, rise.z).length() > 0.2 {
            continue;
        }
        let Some(mesh) = level.scene.nodes[model.node]
            .mesh
            .map(|m| &level.scene.meshes[m])
        else {
            continue;
        };
        let (lo, hi) = mesh.primitives.iter().fold(
            (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
            |(lo, hi), p| (lo.min(p.min), hi.max(p.max)),
        );
        world.place_models(level, &first);
        world.place_models(level, &first);
        let centre = a.transform_point3((lo + hi) * 0.5);
        let top = a.transform_point3(hi).y.max(a.transform_point3(lo).y);
        let probe = Filter {
            ignore_actors: true,
            ..Filter::default()
        };
        let Some(floor) = world.ray(
            Vec3::new(centre.x, top + 0.5, centre.z),
            Vec3::new(centre.x, top - 3.0, centre.z),
            &probe,
        ) else {
            continue;
        };
        let mut walker = Walker::new(settings, floor.point + Vec3::Y * 0.01);
        for _ in 0..30 {
            walker.update(world, Vec3::ZERO, DT);
        }
        let on = walker.ground().map(|g| g.hit);
        let from = walker.position;
        let steps = ((peak - animation.start) / DT).ceil() as usize;
        let mut riding = 0;
        for step in 1..=steps + 30 {
            let time = (animation.start + step as f32 * DT).min(peak);
            world.place_models(level, &place(time));
            walker.update(world, Vec3::ZERO, DT);
            riding += usize::from(walker.ground().map(|g| g.hit) == Some(Hit::Model(model.id)));
        }
        println!(
            "lift {:?} ({}): moves {:+.2} m; walker stood on {on:?}, went {:+.2} m, on it {}/{} steps",
            model.id.0,
            model.name.as_deref().unwrap_or("-"),
            rise.y,
            walker.position.y - from.y,
            riding,
            steps + 30,
        );
    }
}

/// The time at which node `node` is furthest up or down from its place
/// `a` at the start, sampled 30 times a second, and how far it has moved.
fn vertical_peak(
    animation: &scene::Animation,
    place: &impl Fn(f32) -> Vec<Mat4>,
    node: usize,
    a: Mat4,
) -> (f32, Vec3) {
    let samples = ((animation.end - animation.start) * SAMPLES_PER_SECOND).ceil() as usize;
    (0..=samples)
        .map(|i| (animation.start + i as f32 / SAMPLES_PER_SECOND).min(animation.end))
        .filter_map(|t| {
            Some((
                t,
                place(t).get(node)?.w_axis.truncate() - a.w_axis.truncate(),
            ))
        })
        .fold((animation.start, Vec3::ZERO), |best, (t, d)| {
            if d.y.abs() > best.1.y.abs() {
                (t, d)
            } else {
                best
            }
        })
}

fn ms(clock: Instant) -> f64 {
    clock.elapsed().as_secs_f64() * 1000.0
}
