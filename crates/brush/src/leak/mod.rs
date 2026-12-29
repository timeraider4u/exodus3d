//! Whether a level is closed off: a flood through the empty space from
//! outside the level. If it reaches an entity, the level leaks, and the
//! path from that entity to the outside shows where the hole is.
//!
//! The same flood tells which faces look out of the level, into space a
//! player never reaches; the build leaves those out.
//!
//! The space is cut into cubes. A cube counts as filled when it overlaps
//! a sealing brush, so a gap narrower than about two cubes may count as
//! closed.

use std::collections::VecDeque;

use crate::geometry::{Plane, Solid, V3};

/// Edge of a cube of the flood, in map units, unless the level is so large
/// that the cubes would be too many.
pub const DEFAULT_CELL: f64 = 16.0;

/// The most cubes the flood uses; larger levels get larger cubes.
pub const MAX_CELLS: usize = 1 << 25;

/// How far, in map units, a cube must reach into a brush to count as
/// filled: cubes that only touch a brush stay empty.
const TOUCH: f64 = 1e-3;

/// Mark of a cube that overlaps a sealing brush. Values 0–5 mark a cube
/// the flood reached from the neighbour in that direction of [`STEPS`].
const FILLED: u8 = 0xff;
/// Mark of an empty cube not reached yet.
const OPEN: u8 = 0xfe;
/// Mark of the cube where the flood from outside starts.
const OUTSIDE: u8 = 0xfd;
/// A cube reached from an enclosed entity (see [`Flood::inhabit`]).
const INHABITED: u8 = 0xfc;

/// The six steps between neighbouring cubes.
const STEPS: [[i64; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

/// A leak: an entity the outside reaches.
#[derive(Debug, Clone, PartialEq)]
pub struct Leak {
    /// Index of the entity in the `.map`.
    pub entity: usize,
    /// The path from the entity to outside the level, in map units: the
    /// centres of the cubes passed, without points in a straight line.
    pub path: Vec<V3>,
}

/// What the flood found.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LeakCheck {
    /// The first entity the outside reaches, if any.
    pub leak: Option<Leak>,
    /// Entities inside a sealing brush.
    pub in_walls: Vec<usize>,
    /// Entities so close to a brush that their cube overlaps it, so that
    /// the flood cannot tell where they are.
    pub near_walls: usize,
    /// Entities outside the box around all brushes: placed by mistake,
    /// or left over; they are not counted as leaks.
    pub outside: Vec<usize>,
    /// Entities in space that the outside does not reach.
    pub enclosed: usize,
    /// Edge of the cubes used, in map units.
    pub cell: f64,
}

struct Grid {
    lo: V3,
    cell: f64,
    size: [usize; 3],
    cells: Vec<u8>,
}

impl Grid {
    fn index(&self, c: [usize; 3]) -> usize {
        (c[2] * self.size[1] + c[1]) * self.size[0] + c[0]
    }

    fn coord(&self, i: usize) -> [usize; 3] {
        let x = i % self.size[0];
        let y = (i / self.size[0]) % self.size[1];
        [x, y, i / (self.size[0] * self.size[1])]
    }

    fn cell_of(&self, p: V3) -> Option<[usize; 3]> {
        let mut c = [0usize; 3];
        for i in 0..3 {
            let k = ((p[i] - self.lo[i]) / self.cell).floor();
            if !(k >= 0.0 && k < self.size[i] as f64) {
                return None;
            }
            c[i] = k as usize;
        }
        Some(c)
    }

    fn centre(&self, c: [usize; 3]) -> V3 {
        std::array::from_fn(|i| self.lo[i] + (c[i] as f64 + 0.5) * self.cell)
    }

    fn step(&self, c: [usize; 3], d: [i64; 3]) -> Option<[usize; 3]> {
        let mut out = [0usize; 3];
        for i in 0..3 {
            let v = c[i] as i64 + d[i];
            if v < 0 || v >= self.size[i] as i64 {
                return None;
            }
            out[i] = v as usize;
        }
        Some(out)
    }

    /// Marks the cubes a solid overlaps as filled.
    fn fill<F: Clone>(&mut self, solid: &Solid<F>) {
        let Some((lo, hi)) = solid.bounds() else {
            return;
        };
        let (Some(a), Some(b)) = (self.cell_of(lo), self.cell_of(hi)) else {
            return;
        };
        for z in a[2]..=b[2] {
            for y in a[1]..=b[1] {
                for x in a[0]..=b[0] {
                    let lo = self.centre([x, y, z]).map(|v| v - self.cell * 0.5);
                    // The cube overlaps the solid unless it lies in front
                    // of one of the solid's planes: test the corner that
                    // reaches furthest behind each plane.
                    let inside = solid.faces.iter().all(|(plane, _)| {
                        let corner: V3 = std::array::from_fn(|i| {
                            lo[i]
                                + if plane.normal[i] < 0.0 {
                                    self.cell
                                } else {
                                    0.0
                                }
                        });
                        plane.side(corner) < -TOUCH
                    });
                    if inside {
                        let i = self.index([x, y, z]);
                        self.cells[i] = FILLED;
                    }
                }
            }
        }
    }
}

/// The smallest box around all solids.
fn bounds<F: Clone>(solids: &[Solid<F>]) -> Option<(V3, V3)> {
    solids.iter().filter_map(Solid::bounds).reduce(|a, b| {
        (
            std::array::from_fn(|i| a.0[i].min(b.0[i])),
            std::array::from_fn(|i| a.1[i].max(b.1[i])),
        )
    })
}

/// Where a point lies, for the flood.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// In space the outside reaches.
    Outside,
    /// In space the outside does not reach.
    Enclosed,
    /// In a cube that overlaps a sealing brush, so the flood cannot tell.
    Filled,
    /// Beyond the box around all brushes.
    Beyond,
}

/// The cubes of a level after the flood from outside.
pub struct Flood {
    grid: Grid,
    /// The planes of each sealing solid, to tell an entity in a wall from
    /// one beside it.
    solids: Vec<Vec<Plane>>,
}

/// How far in front of a face, in cubes, [`Flood::faces_outside`] looks
/// for a cube that no brush overlaps.
const LOOK_AHEAD: [f64; 3] = [0.75, 1.5, 2.5];

impl Flood {
    /// Fills the cubes that the `solids` overlap and floods the rest from
    /// outside. `cell` is the cubes' edge, in map units; it grows when the
    /// level would need more than [`MAX_CELLS`]. `None` when there are no
    /// solids.
    #[must_use]
    pub fn new<F: Clone>(solids: &[Solid<F>], cell: f64) -> Option<Self> {
        Self::capped(solids, cell, MAX_CELLS)
    }

    /// [`Flood::new`] with at most `max_cells` cubes.
    fn capped<F: Clone>(solids: &[Solid<F>], cell: f64, max_cells: usize) -> Option<Self> {
        let (lo, hi) = bounds(solids)?;
        let mut cell = cell.max(1.0);
        // One cube of space all round, so that the outside is connected.
        let size = loop {
            let size: [usize; 3] =
                std::array::from_fn(|i| ((hi[i] - lo[i]) / cell).ceil() as usize + 2);
            if size.iter().product::<usize>() <= max_cells {
                break size;
            }
            cell *= 2.0;
        };
        let mut grid = Grid {
            lo: lo.map(|v| v - cell),
            cell,
            size,
            cells: vec![OPEN; size.iter().product()],
        };
        for solid in solids {
            grid.fill(solid);
        }
        let mut queue = VecDeque::new();
        let corner = grid.index([0, 0, 0]);
        grid.cells[corner] = OUTSIDE;
        queue.push_back(corner);
        while let Some(i) = queue.pop_front() {
            let c = grid.coord(i);
            for (d, step) in STEPS.iter().enumerate() {
                let Some(n) = grid.step(c, *step) else {
                    continue;
                };
                let j = grid.index(n);
                if grid.cells[j] == OPEN {
                    // Remember the way back: the opposite step.
                    grid.cells[j] = (d ^ 1) as u8;
                    queue.push_back(j);
                }
            }
        }
        let solids = solids
            .iter()
            .map(|s| s.faces.iter().map(|(plane, _)| *plane).collect())
            .collect();
        Some(Self { grid, solids })
    }

    /// Edge of the cubes, in map units.
    #[must_use]
    pub fn cell(&self) -> f64 {
        self.grid.cell
    }

    /// Where `p` lies.
    #[must_use]
    pub fn place(&self, p: V3) -> Place {
        match self
            .grid
            .cell_of(p)
            .map(|c| self.grid.cells[self.grid.index(c)])
        {
            None => Place::Beyond,
            Some(FILLED) => Place::Filled,
            Some(OPEN | INHABITED) => Place::Enclosed,
            Some(_) => Place::Outside,
        }
    }

    /// Floods the enclosed space from `points` (in map units), so that
    /// [`Flood::faces_unreached`] can tell the space entities are in from
    /// sealed pockets that nothing reaches.
    pub fn inhabit(&mut self, points: &[V3]) {
        let grid = &mut self.grid;
        let mut queue: VecDeque<usize> = points
            .iter()
            .filter_map(|&p| grid.cell_of(p))
            .map(|c| grid.index(c))
            .filter(|&i| grid.cells[i] == OPEN)
            .collect();
        for &i in &queue {
            grid.cells[i] = INHABITED;
        }
        while let Some(i) = queue.pop_front() {
            let c = grid.coord(i);
            for step in &STEPS {
                let Some(n) = grid.step(c, *step) else {
                    continue;
                };
                let j = grid.index(n);
                if grid.cells[j] == OPEN {
                    grid.cells[j] = INHABITED;
                    queue.push_back(j);
                }
            }
        }
    }

    /// Whether the space in front of `p` (on a face with the given unit
    /// `normal`) is space that no entity reaches through
    /// [`Flood::inhabit`]: outside, or a sealed pocket. The first cube in
    /// front that no brush overlaps decides; `None` when every cube looked
    /// at overlaps a brush.
    #[must_use]
    pub fn faces_unreached(&self, p: V3, normal: V3) -> Option<bool> {
        LOOK_AHEAD.iter().find_map(|&k| {
            let at = std::array::from_fn(|i| p[i] + normal[i] * k * self.grid.cell);
            match self
                .grid
                .cell_of(at)
                .map(|c| self.grid.cells[self.grid.index(c)])
            {
                Some(FILLED) => None,
                Some(INHABITED) => Some(false),
                _ => Some(true),
            }
        })
    }

    /// Sorts the `entities` (index and position, in map units) by where
    /// they lie, and gives the way out from the first that the outside
    /// reaches.
    #[must_use]
    pub fn check(&self, entities: &[(usize, V3)]) -> LeakCheck {
        let mut out = LeakCheck {
            cell: self.grid.cell,
            ..LeakCheck::default()
        };
        for &(entity, p) in entities {
            match self.place(p) {
                Place::Beyond => out.outside.push(entity),
                Place::Filled => {
                    let inside = self
                        .solids
                        .iter()
                        .any(|planes| planes.iter().all(|plane| plane.side(p) < -TOUCH));
                    if inside {
                        out.in_walls.push(entity);
                    } else {
                        out.near_walls = out.near_walls.saturating_add(1);
                    }
                }
                Place::Enclosed => out.enclosed = out.enclosed.saturating_add(1),
                Place::Outside => {
                    if out.leak.is_none()
                        && let Some(c) = self.grid.cell_of(p)
                    {
                        out.leak = Some(Leak {
                            entity,
                            path: path(&self.grid, p, c),
                        });
                    }
                }
            }
        }
        out
    }
}

/// Floods from outside the `solids` and sorts the `entities` (index and
/// position, in map units) by where they lie; see [`Flood`].
#[must_use]
pub fn check<F: Clone>(solids: &[Solid<F>], entities: &[(usize, V3)], cell: f64) -> LeakCheck {
    match Flood::new(solids, cell) {
        Some(flood) => flood.check(entities),
        None => LeakCheck {
            outside: entities.iter().map(|&(entity, _)| entity).collect(),
            cell,
            ..LeakCheck::default()
        },
    }
}

/// The way from cube `c` back to the outside corner, as points.
fn path(grid: &Grid, start: V3, mut c: [usize; 3]) -> Vec<V3> {
    let mut points = vec![start];
    let mut last_step = None;
    loop {
        let mark = grid.cells[grid.index(c)];
        let Some(step) = STEPS.get(usize::from(mark)) else {
            break;
        };
        let Some(next) = grid.step(c, *step) else {
            break;
        };
        // Only the cubes where the way turns.
        if last_step != Some(mark) {
            points.push(grid.centre(c));
        }
        last_step = Some(mark);
        c = next;
    }
    points.push(grid.centre(c));
    points
}

#[cfg(test)]
mod tests;
