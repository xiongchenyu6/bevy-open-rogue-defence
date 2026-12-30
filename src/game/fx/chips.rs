//! Small solid things: stones out of the wall, splinters of ice, coins, arrows, swords; and waves and
//! whirlwinds. One mesh holds a stock of each; a record in the sheet says where each of them is.
use super::TEXELS;
use crate::game::stage::LOOK;
use bevy::{
    mesh::PrimitiveTopology, prelude::*, render::render_resource::AsBindGroup, shader::ShaderRef,
};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Solid {
    Stone,
    Shard,
    Coin,
    /// Points along +z.
    Arrow,
    /// Sword with a guard and a grip; points along +z.
    Blade,
    /// Flat sickle that flies along +z with its bulge ahead.
    Sickle,
    /// A wave that rolls towards +x. Its size is how far it reaches, how high and how wide it is.
    Breaker,
    /// The same as a ring that runs outwards: how broad it is, how high, and its radius.
    Swell,
    /// A whirlwind: its radius at the top, its height, and how far it bends.
    Funnel,
}

impl Solid {
    /// How the shader paints it, and whether it also gives it its form.
    const fn paint(self) -> f32 {
        match self {
            Self::Stone | Self::Coin | Self::Arrow | Self::Sickle => 0.0,
            Self::Breaker => 1.0,
            Self::Swell => 2.0,
            Self::Funnel => 3.0,
            Self::Blade => 4.0,
            Self::Shard => 5.0,
        }
    }
}

/// How many of each kind there can be at once.
const STOCK: [(Solid, usize); 9] = [
    (Solid::Stone, 240),
    (Solid::Shard, 312),
    (Solid::Coin, 80),
    (Solid::Arrow, 64),
    (Solid::Blade, 24),
    (Solid::Sickle, 24),
    (Solid::Breaker, 6),
    (Solid::Swell, 10),
    (Solid::Funnel, 8),
];
pub const SLOTS: usize = 768;
/// Records are kept a little longer than there are bodies for them.
pub const MOST: usize = 600;

const ROAD: f32 = 5.3;
const CHEST: Vec3 = Vec3::new(0.0, 1.2, 0.0);

#[derive(Clone, Copy, Debug)]
pub struct Chip {
    pub kind: Solid,
    pub at: Vec3,
    pub turn: Quat,
    pub size: Vec3,
    pub colour: Vec3,
    /// How much of its colour it gives off by itself; above 1 only its cracks do, like embers.
    pub glow: f32,
    pub going: Vec3,
    /// What is added to its size in a second.
    pub grows: Vec3,
    /// It shoots up to its size in this many seconds.
    pub rises: f32,
    /// Axis times radians per second.
    pub spin: Vec3,
    pub weight: f32,
    pub bounce: f32,
    pub life: f32,
    pub wait: f32,
    /// Loot: it flies to the hero after this many seconds.
    pub home: Option<f32>,
    age: f32,
}

impl Chip {
    /// It is gone within a moment.
    pub(super) fn end(&mut self) {
        self.life = self.life.min(self.age + 0.4);
    }

    pub fn new(kind: Solid, at: Vec3, size: f32) -> Self {
        Self {
            kind,
            at,
            turn: Quat::IDENTITY,
            size: Vec3::splat(size),
            colour: Vec3::ONE,
            glow: 0.0,
            going: Vec3::ZERO,
            grows: Vec3::ZERO,
            rises: 0.0,
            spin: Vec3::ZERO,
            weight: 16.0,
            bounce: 0.35,
            life: 1.2,
            wait: 0.0,
            home: None,
            age: 0.0,
        }
    }

    /// Points where it flies.
    pub fn flying(mut self, along: Vec3) -> Self {
        self.turn = Quat::from_rotation_arc(Vec3::Z, along.normalize_or(Vec3::Z));
        self.weight = 0.0;
        self
    }

    /// Points where it flies, with its flat side to the viewer.
    pub fn shown(mut self, along: Vec3) -> Self {
        let along = along.normalize_or(Vec3::Z);
        let up = LOOK.reject_from_normalized(along) * -1.0;
        let up = up.normalize_or(along.any_orthonormal_vector());
        self.turn = Quat::from_mat3(&Mat3::from_cols(up.cross(along), up, along));
        self.weight = 0.0;
        self
    }

    pub(super) fn fly(&mut self, dt: f32, hero: Vec3) -> bool {
        if self.wait > 0.0 {
            self.wait -= dt;
            return true;
        }
        self.age += dt;
        if let Some(rest) = self.home
            && self.age > rest
        {
            let target = hero + CHEST;
            let pull = (self.age - rest) * 26.0;
            self.at = self.at.lerp(target, 1.0 - (-pull * dt).exp());
            return self.at.distance_squared(target) > 0.16 && self.age < self.life + rest + 2.0;
        }
        self.going.y -= self.weight * dt;
        self.at += self.going * dt;
        self.size += self.grows * dt;
        self.turn = Quat::from_scaled_axis(self.spin * dt) * self.turn;
        let floor = self.size.min_element() * 0.5;
        // beside the road it falls into the valley
        if self.weight > 0.0 && self.at.y < floor && self.at.y > -0.6 && self.at.z.abs() < ROAD {
            self.at.y = floor;
            self.going.y = -self.going.y * self.bounce;
            if self.going.y < 0.8 {
                self.going.y = 0.0;
            }
            self.going.x *= 0.55;
            self.going.z *= 0.55;
            self.spin *= 0.4;
        }
        self.age < self.life || self.home.is_some()
    }

    fn write(&self, texels: &mut [Vec4]) {
        let left = if self.home.is_some() {
            1.0
        } else {
            ((self.life - self.age) / (self.life * 0.25)).clamp(0.0, 1.0)
        };
        let seen = f32::from(self.wait <= 0.0);
        let grown = if self.rises > 0.0 {
            (self.age / self.rises).min(1.0)
        } else {
            1.0
        };
        // a wave sinks where it is, everything else shrinks away
        let size = if self.kind == Solid::Swell {
            self.size * Vec3::new(1.0, left, 1.0)
        } else {
            self.size * left * grown
        };
        texels[0] = self.at.extend(seen);
        texels[1] = Vec4::from(self.turn);
        texels[2] = size.extend(self.glow);
        texels[3] = self.colour.extend(self.kind.paint());
        texels[4] = Vec4::X * (self.age / self.life).min(1.0);
    }
}

/// Gives every chip a body of its kind, as long as there are some.
pub(super) fn write<'a>(chips: impl Iterator<Item = &'a Chip>, texels: &mut [Vec4]) {
    let mut next = [0; STOCK.len()];
    let first = |kind: usize| STOCK[..kind].iter().map(|(_, count)| count).sum::<usize>();
    for chip in chips {
        let kind = chip.kind as usize;
        if next[kind] == STOCK[kind].1 {
            continue;
        }
        let slot = first(kind) + next[kind];
        next[kind] += 1;
        chip.write(&mut texels[slot * TEXELS..(slot + 1) * TEXELS]);
    }
    for (kind, used) in next.into_iter().enumerate() {
        for slot in first(kind) + used..first(kind) + STOCK[kind].1 {
            texels[slot * TEXELS].w = 0.0;
        }
    }
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct ChipMaterial {
    #[texture(
        0,
        sample_type = "float",
        filterable = false,
        visibility(vertex, fragment)
    )]
    pub rows: Handle<Image>,
    #[texture(
        1,
        sample_type = "float",
        filterable = false,
        visibility(vertex, fragment)
    )]
    pub sheet: Handle<Image>,
}

impl Material for ChipMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/fx_solid.wgsl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "shaders/fx_solid.wgsl".into()
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
}

type Face = [Vec3; 3];

fn quad(a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> [Face; 2] {
    [[a, b, c], [a, c, d]]
}

/// A box from one corner to the other.
fn block(low: Vec3, high: Vec3) -> Vec<Face> {
    let middle = (low + high) * 0.5;
    let half = (high - low) * 0.5;
    [Vec3::X, Vec3::Y, Vec3::Z]
        .into_iter()
        .flat_map(|out| [out, -out])
        .flat_map(|out| {
            let side = Vec3::new(out.y, out.z, out.x);
            let up = out.cross(side);
            let corner = |x: f32, y: f32| middle + (out + side * x + up * y) * half;
            quad(
                corner(-1.0, -1.0),
                corner(1.0, -1.0),
                corner(1.0, 1.0),
                corner(-1.0, 1.0),
            )
        })
        .collect()
}

/// A bar between two square ends along z.
fn bar(z: [f32; 2], half: [f32; 2]) -> Vec<Face> {
    let ring = |k: usize| {
        [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]
            .map(|[x, y]| Vec3::new(x * half[k], y * half[k], z[k]))
    };
    let (a, b) = (ring(0), ring(1));
    let mut faces: Vec<Face> = (0..4)
        .flat_map(|i| quad(a[i], a[(i + 1) % 4], b[(i + 1) % 4], b[i]))
        .collect();
    faces.extend(quad(a[3], a[2], a[1], a[0]));
    faces.extend(quad(b[0], b[1], b[2], b[3]));
    faces
}

/// A ball of eighty faces with lumps and hollows.
fn rock() -> Vec<Face> {
    const LONG: f32 = 1.618_034;
    let points = [
        [-1.0, LONG, 0.0],
        [1.0, LONG, 0.0],
        [-1.0, -LONG, 0.0],
        [1.0, -LONG, 0.0],
        [0.0, -1.0, LONG],
        [0.0, 1.0, LONG],
        [0.0, -1.0, -LONG],
        [0.0, 1.0, -LONG],
        [LONG, 0.0, -1.0],
        [LONG, 0.0, 1.0],
        [-LONG, 0.0, -1.0],
        [-LONG, 0.0, 1.0],
    ]
    .map(|point| Vec3::from(point).normalize());
    let faces = [
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];
    let lump = |p: Vec3| {
        let wave =
            (p.x * 5.1 + 1.3).sin() * (p.y * 4.3 + 0.7).sin() + (p.z * 6.7 + 2.1).sin() * 0.6;
        p * (0.44 + 0.055 * wave)
    };
    faces
        .iter()
        .flat_map(|face| {
            let [a, b, c] = face.map(|i| points[i]);
            let [ab, bc, ca] = [a + b, b + c, c + a].map(Vec3::normalize);
            [[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]].map(|face| face.map(lump))
        })
        .collect()
}

fn body(kind: Solid) -> Vec<Face> {
    match kind {
        Solid::Stone => rock(),
        Solid::Shard => {
            let ring = [0.0, 0.25, 0.5, 0.75]
                .map(|t: f32| Vec3::new((t * TAU).cos() * 0.26, (t * TAU).sin() * 0.2, -0.2));
            let (tip, end) = (Vec3::Z * 0.8, Vec3::NEG_Z * 0.5);
            (0..4)
                .flat_map(|i| {
                    let (a, b) = (ring[i], ring[(i + 1) % 4]);
                    [[a, b, tip], [b, a, end]]
                })
                .collect()
        }
        Solid::Coin => {
            let rim = |i: usize, y: f32| {
                let turn = i as f32 / 8.0 * TAU;
                Vec3::new(turn.cos() * 0.5, y, turn.sin() * 0.5)
            };
            let mut faces = Vec::new();
            for i in 0..8 {
                let (a, b) = (rim(i, 0.07), rim(i + 1, 0.07));
                let (c, d) = (rim(i, -0.07), rim(i + 1, -0.07));
                faces.extend(quad(a, b, d, c));
                if (1..7).contains(&i) {
                    faces.push([rim(0, 0.07), b, a]);
                    faces.push([rim(0, -0.07), c, d]);
                }
            }
            faces
        }
        Solid::Arrow => {
            let mut faces = bar([-0.5, 0.36], [0.018, 0.018]);
            faces.extend(bar([0.30, 0.52], [0.06, 0.002]));
            for axis in [Vec3::X, Vec3::Y] {
                let feather = [
                    axis * -0.075 + Vec3::Z * -0.52,
                    axis * 0.075 + Vec3::Z * -0.52,
                    axis * 0.06 + Vec3::Z * -0.28,
                    axis * -0.06 + Vec3::Z * -0.28,
                ];
                let [a, b, c, d] = feather;
                faces.extend(quad(a, b, c, d));
                faces.extend(quad(d, c, b, a));
            }
            faces
        }
        Solid::Blade => {
            // four faces with a ridge on both sides, and a point
            let ring = |z: f32, wide: f32| {
                [
                    Vec3::new(wide, 0.0, z),
                    Vec3::new(0.0, 0.016, z),
                    Vec3::new(-wide, 0.0, z),
                    Vec3::new(0.0, -0.016, z),
                ]
            };
            let (root, end, tip) = (ring(-0.24, 0.056), ring(0.36, 0.046), Vec3::Z * 0.5);
            let mut faces: Vec<Face> = (0..4)
                .flat_map(|i| {
                    let k = (i + 1) % 4;
                    let mut side = quad(root[i], root[k], end[k], end[i]).to_vec();
                    side.push([end[i], end[k], tip]);
                    side
                })
                .collect();
            faces.extend(block(
                Vec3::new(-0.14, -0.026, -0.28),
                Vec3::new(0.14, 0.026, -0.235),
            ));
            faces.extend(bar([-0.45, -0.28], [0.020, 0.020]));
            faces.extend(bar([-0.50, -0.45], [0.036, 0.036]));
            faces
        }
        Solid::Sickle => {
            const STEPS: usize = 10;
            // outer edge, ridge and inner edge meet in the two points
            let at = |i: usize, deep: f32, high: f32| {
                let turn = (i as f32 / STEPS as f32 - 0.5) * PI;
                Vec3::new(
                    turn.sin() * 0.5,
                    high * turn.cos(),
                    turn.cos() * 0.5 * deep - 0.2,
                )
            };
            (0..STEPS)
                .flat_map(|i| {
                    let [a, b] = [i, i + 1].map(|i| [at(i, 1.0, 0.0), at(i, 0.45, 0.0)]);
                    [0.055, -0.055].into_iter().flat_map(move |high| {
                        let (c, d) = (at(i, 0.78, high), at(i + 1, 0.78, high));
                        let mut faces = quad(a[0], b[0], d, c).to_vec();
                        faces.extend(quad(c, d, b[1], a[1]));
                        if high < 0.0 {
                            for face in &mut faces {
                                face.swap(1, 2);
                            }
                        }
                        faces
                    })
                })
                // in the points two corners fall together
                .filter(|[a, b, c]| (b - a).cross(c - a).length() > 1e-6)
                .collect()
        }
        // a cloth whose corners say which part of the body they are: x from the back of a wave to its
        // foot or from the foot of a whirlwind to its top, z along the crest or around. The shader
        // gives it its form.
        Solid::Breaker | Solid::Swell | Solid::Funnel => {
            const ROUND: usize = 22;
            const LONG: usize = 30;
            let point = |i: usize, k: usize| {
                Vec3::new(i as f32 / ROUND as f32, 0.0, k as f32 / LONG as f32 - 0.5)
            };
            (0..ROUND)
                .flat_map(|i| (0..LONG).map(move |k| (i, k)))
                .flat_map(|(i, k)| {
                    quad(
                        point(i, k),
                        point(i, k + 1),
                        point(i + 1, k + 1),
                        point(i + 1, k),
                    )
                })
                .collect()
        }
    }
}

/// The whole stock. Every corner carries the number of its record; faces are flat.
pub(super) fn mesh() -> Mesh {
    let (mut positions, mut normals, mut uvs) = (Vec::new(), Vec::new(), Vec::new());
    let mut slot = 0;
    for (kind, count) in STOCK {
        let faces = body(kind);
        for _ in 0..count {
            for face in &faces {
                let normal = (face[1] - face[0])
                    .cross(face[2] - face[0])
                    .normalize_or(Vec3::Y);
                for point in face {
                    positions.push(point.to_array());
                    normals.push(normal.to_array());
                    uvs.push([slot as f32, point.z]);
                }
            }
            slot += 1;
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bodies_face_outwards() {
        for (kind, _) in STOCK {
            // a cloth has no form before the shader gives it one, and feathers have both sides
            if matches!(
                kind,
                Solid::Breaker | Solid::Swell | Solid::Funnel | Solid::Arrow
            ) {
                continue;
            }
            for face in body(kind) {
                let middle = (face[0] + face[1] + face[2]) / 3.0;
                let normal = (face[1] - face[0]).cross(face[2] - face[0]);
                // a sickle and a sword are not round: what is above looks up, what is below down
                let out = match kind {
                    Solid::Sickle => Vec3::Y * middle.y,
                    Solid::Blade if middle.z > -0.23 => middle.with_z(0.0),
                    Solid::Blade => continue,
                    _ => middle,
                };
                assert!(normal.dot(out) > 0.0, "{kind:?} {face:?}");
            }
        }
    }

    #[test]
    fn stones_come_to_rest_on_the_road_and_fall_beside_it() {
        let mut chip = Chip::new(Solid::Stone, Vec3::Y * 2.0, 0.3);
        chip.life = 10.0;
        chip.going = Vec3::X * 2.0;
        for _ in 0..240 {
            chip.fly(1.0 / 60.0, Vec3::ZERO);
        }
        assert!((chip.at.y - 0.15).abs() < 1e-3 && chip.going.length() < 0.01);
        let mut chip = Chip::new(Solid::Stone, Vec3::new(0.0, 1.0, 7.0), 0.3);
        chip.life = 10.0;
        for _ in 0..120 {
            chip.fly(1.0 / 60.0, Vec3::ZERO);
        }
        assert!(chip.at.y < -5.0);
    }

    #[test]
    fn loot_reaches_a_running_hero() {
        let mut chip = Chip::new(Solid::Coin, Vec3::new(6.0, 0.5, 2.0), 0.3);
        chip.home = Some(0.4);
        let mut hero = Vec3::ZERO;
        let mut seconds = 0.0;
        while chip.fly(1.0 / 60.0, hero) {
            hero.x -= 4.0 / 60.0;
            seconds += 1.0 / 60.0;
            assert!(seconds < 1.4, "still at {}", chip.at);
        }
        assert!(chip.at.distance(hero + CHEST) < 0.5);
    }
}
