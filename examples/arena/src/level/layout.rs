//! Where everything in the test level stands, in metres; y is up and the
//! player starts looking along −z, towards the door.
//!
//! A hall 16 m square with four pillars and a low dais leads through a
//! sliding door into a taller room. At that room's far end a ledge 2.5 m
//! high holds two crystals; a lift in front of it carries the player up
//! and down, and can be called from either end.

use runtime::glam::Vec3;

use super::mesh::Block;

/// Material numbers, in the order the level adds them.
pub(crate) const FLOOR: usize = 0;
pub(crate) const WALL: usize = 1;
pub(crate) const CEILING: usize = 2;
pub(crate) const DOOR: usize = 3;
pub(crate) const METAL: usize = 4;

/// Thickness of walls, floor and ceilings.
const THICK: f32 = 0.5;
/// Half the hall's width and depth.
const HALL: f32 = 8.0;
/// Height of the hall's ceiling.
const HALL_HEIGHT: f32 = 4.0;
/// Half the second room's width, and its far wall's z.
const ROOM: f32 = 6.0;
const ROOM_END: f32 = -22.0;
/// Height of the second room's ceiling.
const ROOM_HEIGHT: f32 = 6.0;
/// Half the doorway's width, and its height.
const DOORWAY: f32 = 1.0;
const DOORWAY_HEIGHT: f32 = 3.0;
/// The ledge: its front edge's z and its top.
const LEDGE_FRONT: f32 = -16.0;
pub(crate) const LEDGE_TOP: f32 = 2.5;
/// The dais in the middle of the hall: half its width, and its height.
const DAIS: f32 = 2.0;
const DAIS_HEIGHT: f32 = 0.3;
/// Pillars: half their width, and their centres' distance from the
/// hall's middle along x and z.
const PILLAR: f32 = 0.5;
const PILLAR_OFFSET: f32 = 4.5;

/// Where the player starts, on the floor near the hall's south wall.
pub(crate) const START: Vec3 = Vec3::new(0.0, 0.0, 6.0);

/// The door: where its node stands (the doorway's bottom middle), its slab
/// around that point, how far it slides up and in how many seconds.
pub(crate) const DOOR_AT: Vec3 = Vec3::new(0.0, 0.0, -HALL - THICK * 0.5);
pub(crate) const DOOR_SLAB: Block = Block::new(
    Vec3::new(-DOORWAY, 0.0, -DOOR_HALF_THICK),
    Vec3::new(DOORWAY, DOORWAY_HEIGHT, DOOR_HALF_THICK),
    DOOR,
);
/// Half the door's thickness.
const DOOR_HALF_THICK: f32 = 0.1;
/// How much of the open door still shows below the lintel.
const DOOR_LIP: f32 = 0.1;
pub(crate) const DOOR_RISE: f32 = DOORWAY_HEIGHT - DOOR_LIP;
pub(crate) const DOOR_SECONDS: f32 = 1.0;

/// The lift: its node stands on the floor in front of the ledge; its
/// platform is 2 m square and 0.2 m high (a step the player can climb),
/// and it rises to the ledge's top.
pub(crate) const LIFT_AT: Vec3 = Vec3::new(0.0, 0.0, LEDGE_FRONT + LIFT_HALF);
const LIFT_HALF: f32 = 1.0;
const LIFT_STEP: f32 = 0.2;
pub(crate) const LIFT_PLATFORM: Block = Block::new(
    Vec3::new(-LIFT_HALF, 0.0, -LIFT_HALF),
    Vec3::new(LIFT_HALF, LIFT_STEP, LIFT_HALF),
    METAL,
);
pub(crate) const LIFT_RISE: f32 = LEDGE_TOP - LIFT_STEP;
pub(crate) const LIFT_SECONDS: f32 = 2.5;

/// A light: position, linear RGB colour and range in metres.
pub(crate) struct LightSpot {
    pub(crate) at: Vec3,
    pub(crate) color: Vec3,
    pub(crate) range: f32,
}

const WARM: Vec3 = Vec3::new(1.0, 0.85, 0.7);
const COOL: Vec3 = Vec3::new(0.7, 0.85, 1.0);

const fn light(x: f32, y: f32, z: f32, color: Vec3, range: f32) -> LightSpot {
    LightSpot {
        at: Vec3::new(x, y, z),
        color,
        range,
    }
}

/// The level's lights: four in the hall, three in the second room.
pub(crate) const LIGHTS: [LightSpot; 7] = [
    light(-3.0, 3.5, -3.0, WARM, 10.0),
    light(3.0, 3.5, -3.0, WARM, 10.0),
    light(-3.0, 3.5, 3.0, WARM, 10.0),
    light(3.0, 3.5, 3.0, WARM, 10.0),
    light(0.0, 5.5, -11.0, COOL, 12.0),
    light(-4.0, 5.5, -19.0, COOL, 9.0),
    light(4.0, 5.5, -19.0, COOL, 9.0),
];

/// Crystals: where each floats (its centre), and its score.
pub(crate) const CRYSTALS: [(Vec3, i64); 8] = [
    (Vec3::new(-6.0, 1.0, 6.0), 1),
    (Vec3::new(6.0, 1.0, 6.0), 1),
    (Vec3::new(0.0, DAIS_HEIGHT + 1.0, 0.0), 1),
    (Vec3::new(6.0, 1.0, -6.0), 1),
    (Vec3::new(-4.5, 1.0, -11.0), 1),
    (Vec3::new(4.5, 1.0, -11.0), 1),
    (Vec3::new(-4.0, LEDGE_TOP + 1.0, -19.0), 5),
    (Vec3::new(4.0, LEDGE_TOP + 1.0, -19.0), 5),
];

fn block(lo: [f32; 3], hi: [f32; 3], material: usize) -> Block {
    Block::new(Vec3::from(lo), Vec3::from(hi), material)
}

/// The static world: floor, walls, ceilings, pillars, dais and ledge.
pub(crate) fn world_blocks() -> Vec<Block> {
    let (h, t) = (HALL, THICK);
    let mut out = vec![
        // One floor under both rooms.
        block([-h - t, -t, ROOM_END - t], [h + t, 0.0, h + t], FLOOR),
        // The hall's south, west and east walls, and its ceiling.
        block([-h - t, 0.0, h], [h + t, HALL_HEIGHT, h + t], WALL),
        block([-h - t, 0.0, -h], [-h, HALL_HEIGHT, h], WALL),
        block([h, 0.0, -h], [h + t, HALL_HEIGHT, h], WALL),
        block(
            [-h - t, HALL_HEIGHT, -h],
            [h + t, HALL_HEIGHT + t, h + t],
            CEILING,
        ),
        // The wall between the rooms, around the doorway and above it.
        block([-h - t, 0.0, -h - t], [-DOORWAY, ROOM_HEIGHT, -h], WALL),
        block([DOORWAY, 0.0, -h - t], [h + t, ROOM_HEIGHT, -h], WALL),
        block(
            [-DOORWAY, DOORWAY_HEIGHT, -h - t],
            [DOORWAY, ROOM_HEIGHT, -h],
            WALL,
        ),
        // The second room's walls and ceiling.
        block(
            [-ROOM - t, 0.0, ROOM_END],
            [-ROOM, ROOM_HEIGHT, -h - t],
            WALL,
        ),
        block([ROOM, 0.0, ROOM_END], [ROOM + t, ROOM_HEIGHT, -h - t], WALL),
        block(
            [-ROOM - t, 0.0, ROOM_END - t],
            [ROOM + t, ROOM_HEIGHT, ROOM_END],
            WALL,
        ),
        block(
            [-ROOM - t, ROOM_HEIGHT, ROOM_END - t],
            [ROOM + t, ROOM_HEIGHT + t, -h - t],
            CEILING,
        ),
        // The ledge, with a metal face towards the room.
        block(
            [-ROOM, 0.0, ROOM_END],
            [ROOM, LEDGE_TOP, LEDGE_FRONT],
            METAL,
        ),
        block([-DAIS, 0.0, -DAIS], [DAIS, DAIS_HEIGHT, DAIS], METAL),
    ];
    for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let c = Vec3::new(sx * PILLAR_OFFSET, 0.0, sz * PILLAR_OFFSET);
        out.push(Block::new(
            c - Vec3::new(PILLAR, 0.0, PILLAR),
            c + Vec3::new(PILLAR, HALL_HEIGHT, PILLAR),
            WALL,
        ));
    }
    out
}
