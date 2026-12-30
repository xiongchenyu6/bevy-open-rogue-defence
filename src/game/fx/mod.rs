//! Everything that flies, burns and flashes. A blow throws *motes* into the air, flat pieces of
//! light, smoke or paint that `assets/shaders/fx.wgsl` draws by formula, and *chips*, small solid
//! things that tumble, bounce and lie about. They are plain records in a list, not entities, and
//! all of them together are two draw calls.
mod chips;
mod numbers;
mod recipes;

pub use chips::{Chip, Solid};
pub use numbers::Struck;
pub use recipes::{DUST, ICE, Pool, colour_of, hot};

use super::{
    asset_readiness::Needed,
    audio::Cue,
    figures::{Figure, Rows},
    resources::GameSession,
    sheet::{Carrier, Sheet, carry},
    stage::{LOOK, RIGHT, Stage, UP},
};
use bevy::{
    camera::visibility::NoFrustumCulling,
    ecs::system::SystemParam,
    image::{ImageAddressMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor},
    light::NotShadowCaster,
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};

/// The formulas in `fx.wgsl`, in the same order. What the four numbers of [`Mote::how`] mean:
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Shape {
    /// soft ball; how hard its rim is
    Glow,
    /// spark with a tail towards its left
    Streak,
    /// inner radius, raggedness, where an arc begins and how far it goes, in turns
    Ring,
    /// one of the [`Film`]s; how far it is, 0..1, and which
    Film,
    /// piece of lightning; position of its ends in the whole, seed
    Bolt,
    /// length of its grain, speed, seed
    Beam,
    /// ribbon behind a blade; age at its ends, seed, how much wider its outer edge is
    Trail,
    /// warning on the ground, round; how far it is filled, whether a line runs along, flash
    Danger,
    /// the same as a strip along its width; filled, length over breadth, flash
    Strip,
    /// the same as a sector that opens to its right; filled, half angle, flash
    Cone,
    /// circle of signs; turn, how much of it is drawn, corners of its star
    Rune,
    /// glint with four points
    Star,
    /// fold, tone
    Leaf,
    /// flash of a hit; number of needles, seed, how hollow it is, how much longer they are to its right
    Burst,
    /// figure of a number; its place in the row on the sheet
    Digit,
    /// soft shadow
    Shade,
    /// little shield over a head; its [`Crest`]
    Crest,
    /// how much life is left; now, a moment ago
    Bar,
    /// cut that runs along an arc; inner radius, seed, where it begins and how far it goes, in turns
    Cut,
    /// ice on the ground; how much of the circle it covers
    Frozen,
    /// burnt ground; how hot it still is
    Burnt,
    /// thick poison that bubbles
    Slime,
    /// darkness that draws light in, in turning arms; how wide its black middle is
    Maw,
}

/// The signs on [`Shape::Crest`], in the order of the shader.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Crest {
    /// strikes harder or faster
    Up,
    /// brings walls down
    Down,
    /// heals
    Cross,
    /// is guarded
    Ring,
    /// leads or calls others
    Bars,
    /// harms everybody near when it dies
    Burst,
}

/// Little films of `tools/fx/books.py`, in the order of `FILMS` in the shader.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Film {
    /// ball of fire that turns to soot
    Burst,
    /// crown of water
    Splash,
    /// little cloud
    Puff,
    /// burns on and on
    Fire,
    /// three threads of light that wind upwards
    Wisp,
}

impl Film {
    /// Metres across, and how high its middle is.
    const fn size(self) -> (f32, f32) {
        match self {
            Self::Burst => (3.0, 0.75),
            Self::Splash => (2.6, 0.62),
            Self::Puff => (1.7, 0.40),
            Self::Fire => (1.6, 0.62),
            Self::Wisp => (1.8, 0.80),
        }
    }
}

/// Seconds of one round of [`Film::Fire`].
pub const FIRE_ROUND: f32 = 1.35;

#[derive(Clone, Copy, Debug)]
pub struct Mote {
    pub shape: Shape,
    pub at: Vec3,
    /// Half its width and height, as vectors in the world.
    pub wide: Vec3,
    pub high: Vec3,
    pub colour: Vec3,
    /// 0 is pure light, 1 covers what is behind it.
    pub cover: f32,
    pub alpha: f32,
    pub how: Vec4,
    /// What is added to `how` in the course of its life.
    pub change: Vec4,
    pub life: f32,
    /// Seconds before it appears.
    pub wait: f32,
    pub going: Vec3,
    pub drag: f32,
    /// Metres per second squared downwards.
    pub weight: f32,
    /// Its size at the end, as a multiple of that at the start.
    pub grow: f32,
    pub spin: f32,
    /// Shares of its life in which it comes and goes.
    pub fade: Vec2,
    /// It points where it flies.
    pub course: bool,
    /// It lies on the ground.
    pub flat: bool,
    /// Metres towards the viewer: does not move it in the picture, only in front of things.
    pub front: f32,
    age: f32,
}

impl Mote {
    fn shaped(shape: Shape, at: Vec3, wide: Vec3, high: Vec3) -> Self {
        Self {
            shape,
            at,
            wide,
            high,
            colour: Vec3::ONE,
            cover: 0.0,
            alpha: 1.0,
            how: Vec4::ZERO,
            change: Vec4::ZERO,
            life: 0.3,
            wait: 0.0,
            going: Vec3::ZERO,
            drag: 0.0,
            weight: 0.0,
            grow: 1.0,
            spin: 0.0,
            fade: Vec2::new(0.0, 0.4),
            course: false,
            flat: false,
            front: 0.6,
            age: 0.0,
        }
    }

    /// Faces the viewer; `size` is its radius.
    pub fn new(shape: Shape, at: Vec3, size: f32) -> Self {
        Self::shaped(shape, at, RIGHT * size, UP * size)
    }

    /// Lies on the ground around `at`.
    pub fn flat(shape: Shape, at: Vec3, size: f32) -> Self {
        Self {
            flat: true,
            front: 0.12,
            ..Self::shaped(
                shape,
                at.with_y(at.y + 0.03),
                Vec3::X * size,
                Vec3::NEG_Z * size,
            )
        }
    }

    /// A film that stands on the ground at `at`; 1 is the size it was made for.
    pub fn film(film: Film, at: Vec3, scale: f32, life: f32) -> Self {
        let (across, middle) = film.size();
        let mote = Self::new(
            Shape::Film,
            at + Vec3::Y * middle * scale,
            across * 0.5 * scale,
        )
        .life(life)
        .cover(1.0)
        .fade(0.0, 0.0)
        .front(across * 0.3 * scale);
        if film == Film::Fire {
            mote.how([0.0, film as u32 as f32, 0.0, 0.0])
                .change([life / FIRE_ROUND, 0.0, 0.0, 0.0])
                .cover(0.55)
                .fade(0.15, 0.35)
        } else {
            mote.how([0.0, film as u32 as f32, 0.0, 0.0])
                .change([1.0, 0.0, 0.0, 0.0])
        }
    }

    /// A band between two points, turned towards the viewer.
    pub fn band(shape: Shape, from: Vec3, to: Vec3, half_width: f32) -> Self {
        let along = (to - from) * 0.5;
        let side = LOOK.cross(along).normalize_or(UP) * half_width;
        Self::shaped(shape, from + along, along, side)
    }

    /// What a blade has just swept over: grip and tip before and now.
    pub fn ribbon(before: [Vec3; 2], now: [Vec3; 2]) -> Self {
        let ([old_grip, old_tip], [grip, tip]) = (before, now);
        let (inner, outer) = (old_grip.distance(grip), old_tip.distance(tip));
        let wide = (grip + tip - old_grip - old_tip) * 0.25;
        let high = (old_tip + tip - old_grip - grip) * 0.25;
        let middle = (old_grip + old_tip + grip + tip) * 0.25;
        let flares = (outer - inner) / (outer + inner).max(1e-3);
        Self::shaped(Shape::Trail, middle, wide, high).how([0.0, 0.0, 0.0, flares])
    }

    /// Lies in the plane of two directions.
    pub fn plane(shape: Shape, at: Vec3, wide: Vec3, high: Vec3) -> Self {
        Self::shaped(shape, at, wide, high)
    }

    pub fn colour(mut self, colour: Vec3) -> Self {
        self.colour = colour;
        self
    }

    pub fn cover(mut self, cover: f32) -> Self {
        self.cover = cover;
        self
    }

    pub fn alpha(mut self, alpha: f32) -> Self {
        self.alpha = alpha;
        self
    }

    pub fn how(mut self, how: [f32; 4]) -> Self {
        self.how = how.into();
        self
    }

    pub fn change(mut self, change: [f32; 4]) -> Self {
        self.change = change.into();
        self
    }

    pub fn life(mut self, life: f32) -> Self {
        self.life = life;
        self
    }

    pub fn wait(mut self, wait: f32) -> Self {
        self.wait = wait;
        self
    }

    pub fn going(mut self, going: Vec3, drag: f32) -> Self {
        self.going = going;
        self.drag = drag;
        self
    }

    pub fn weight(mut self, weight: f32) -> Self {
        self.weight = weight;
        self
    }

    pub fn grow(mut self, grow: f32) -> Self {
        self.grow = grow;
        self
    }

    /// Turned in its own plane, against the clock.
    pub fn turned(mut self, angle: f32) -> Self {
        (self.wide, self.high) = turn(self.wide, self.high, angle);
        self
    }

    /// Other proportions: how much wider and how much higher.
    pub fn stretched(mut self, wide: f32, high: f32) -> Self {
        self.wide *= wide;
        self.high *= high;
        self
    }

    pub fn spin(mut self, spin: f32) -> Self {
        self.spin = spin;
        self
    }

    pub fn fade(mut self, comes: f32, goes: f32) -> Self {
        self.fade = Vec2::new(comes, goes);
        self
    }

    pub fn course(mut self) -> Self {
        self.course = true;
        self
    }

    pub fn front(mut self, front: f32) -> Self {
        self.front = front;
        self
    }

    /// Moves on; false when its life is over.
    fn fly(&mut self, dt: f32) -> bool {
        if self.wait > 0.0 {
            self.wait -= dt;
            return true;
        }
        self.age += dt;
        self.going.y -= self.weight * dt;
        self.going *= (-self.drag * dt).exp();
        self.at += self.going * dt;
        self.age < self.life
    }

    fn write(&self, texels: &mut [Vec4]) {
        let t = (self.age / self.life.max(1e-3)).clamp(0.0, 1.0);
        let size = 1.0 + (self.grow - 1.0) * (1.0 - (1.0 - t) * (1.0 - t));
        let (mut wide, mut high) = if self.course {
            let along = self.going.normalize_or(RIGHT);
            // seen from the side it is long, from the front short
            let seen = along - LOOK * along.dot(LOOK);
            let side = LOOK.cross(seen).normalize_or(UP);
            (seen * self.wide.length(), side * self.high.length())
        } else {
            turn(self.wide, self.high, self.spin * self.age)
        };
        wide *= size;
        high *= size;
        let comes = if self.fade.x > 0.0 {
            (t / self.fade.x).min(1.0)
        } else {
            1.0
        };
        let goes = if self.fade.y > 0.0 {
            ((1.0 - t) / self.fade.y).min(1.0)
        } else {
            1.0
        };
        let hidden = self.wait > 0.0;
        let at = self.at - LOOK * self.front;
        texels[0] = at.extend(self.shape as u32 as f32);
        texels[1] = wide.extend(t);
        texels[2] = high.extend(self.cover);
        texels[3] = self.colour.extend(if hidden {
            0.0
        } else {
            self.alpha * comes * goes
        });
        texels[4] = self.how + self.change * t;
    }
}

fn turn(wide: Vec3, high: Vec3, angle: f32) -> (Vec3, Vec3) {
    if angle == 0.0 {
        return (wide, high);
    }
    let (sin, cos) = angle.sin_cos();
    let (a, b) = (wide.length(), high.length());
    let (x, y) = (wide / a.max(1e-6), high / b.max(1e-6));
    ((x * cos + y * sin) * a, (y * cos - x * sin) * b)
}

const TEXELS: usize = 5;
/// Records in one row of the sheet.
const ACROSS: usize = 64;
const MOTES: usize = 4096;
/// More than this at once nobody can tell apart.
const SOUNDS: usize = 64;

/// Light that a blow throws on everything around, for a moment.
#[derive(Clone, Copy, Debug)]
struct Flare {
    at: Vec3,
    reach: f32,
    colour: Vec3,
    age: f32,
    life: f32,
}

/// What is in the air right now. Anybody may add to it, at any time of the frame.
#[derive(Resource, Default)]
pub struct Fx {
    motes: Vec<Mote>,
    /// Shown for this frame only: warnings, auras, missiles. Whoever wants them shows them again.
    brief: Vec<Mote>,
    chips: Vec<Chip>,
    brief_chips: Vec<Chip>,
    tolls: Vec<numbers::Toll>,
    /// The heaviest number of the last moments.
    heaviest: f32,
    flares: Vec<Flare>,
    /// Where great fires broke out just now, and how long ago.
    fires: Vec<(Vec3, f32)>,
    /// Where loot flies to.
    pub hero: Vec3,
    /// Pieces of loot that arrived in this frame.
    pub caught: usize,
    /// What is to be heard, and where.
    heard: Vec<(Cue, Vec3)>,
    dice: u32,
}

impl Fx {
    pub fn add(&mut self, mote: Mote) {
        if self.motes.len() < MOTES {
            self.motes.push(mote);
        }
    }

    pub fn show(&mut self, mut mote: Mote) {
        mote.fade = Vec2::ZERO;
        self.brief.push(mote);
    }

    /// A picture that is also heard. What goes on says so in every frame.
    pub(crate) fn sound(&mut self, cue: Cue, at: Vec3) {
        if self.heard.len() < SOUNDS {
            self.heard.push((cue, at));
        }
    }

    pub(crate) fn take_sounds(&mut self) -> Vec<(Cue, Vec3)> {
        std::mem::take(&mut self.heard)
    }

    /// The red ground of this frame.
    pub fn warnings(&self) -> impl Iterator<Item = &Mote> {
        self.brief
            .iter()
            .filter(|mote| matches!(mote.shape, Shape::Danger | Shape::Strip | Shape::Cone))
    }

    #[cfg(test)]
    pub fn motes(&self) -> impl Iterator<Item = &Mote> {
        self.motes.iter()
    }

    pub fn drop(&mut self, chip: Chip) {
        if self.chips.len() < chips::MOST {
            self.chips.push(chip);
        }
    }

    pub fn show_chip(&mut self, chip: Chip) {
        self.brief_chips.push(chip);
    }

    /// Lights up the ground and everybody within `reach`; `colour` may be brighter than 1.
    pub fn flare(&mut self, at: Vec3, reach: f32, colour: Vec3, life: f32) {
        self.flares.push(Flare {
            at,
            reach,
            colour,
            age: 0.0,
            life,
        });
    }

    /// Whether there is room for one more great fire here: a row of them is only a wall of smoke.
    fn catches_fire(&mut self, at: Vec3) -> bool {
        let free = self.fires.iter().all(|(fire, _)| fire.distance(at) > 4.0);
        if free {
            self.fires.push((at, 0.0));
        }
        free
    }

    /// How many things are in the air.
    pub fn count(&self) -> usize {
        self.motes.len() + self.chips.len()
    }

    /// Whatever is in the air is gone within a moment.
    pub fn hush(&mut self) {
        for mote in &mut self.motes {
            mote.life = mote.life.min(mote.age + 0.2);
        }
        for chip in &mut self.chips {
            chip.end();
        }
        self.tolls.clear();
    }

    pub fn clear(&mut self) {
        self.flares.clear();
        self.motes.clear();
        self.brief.clear();
        self.chips.clear();
        self.brief_chips.clear();
        self.tolls.clear();
        self.heaviest = 0.0;
    }

    /// 0..1. Its own dice: how sparks fly must never change how a run goes.
    pub fn unit(&mut self) -> f32 {
        self.dice = self
            .dice
            .wrapping_mul(747_796_405)
            .wrapping_add(2_891_336_453);
        let word = ((self.dice >> ((self.dice >> 28) + 4)) ^ self.dice).wrapping_mul(277_803_737);
        ((word >> 22) ^ word) as f32 / u32::MAX as f32
    }

    pub fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }

    /// Somewhere on a ball of radius 1.
    pub fn anywhere(&mut self) -> Vec3 {
        let y = self.between(-1.0, 1.0);
        let turn = self.unit() * std::f32::consts::TAU;
        let r = (1.0 - y * y).max(0.0).sqrt();
        Vec3::new(turn.cos() * r, y, turn.sin() * r)
    }

    /// Around `direction`, at most `spread` radians away or so.
    pub fn around(&mut self, direction: Vec3, spread: f32) -> Vec3 {
        (direction + self.anywhere() * spread).normalize_or(Vec3::Y)
    }
}

/// What whoever draws in every frame needs: a clock that stands still while the game does, the
/// air and the light.
#[derive(SystemParam)]
pub struct Painter<'w> {
    time: Res<'w, Time>,
    session: Res<'w, GameSession>,
    pub fx: ResMut<'w, Fx>,
    stage: Option<ResMut<'w, Stage>>,
}

impl Painter<'_> {
    pub fn dt(&self) -> f32 {
        if self.session.still() {
            0.0
        } else {
            self.time.delta_secs()
        }
    }

    /// Seconds of the run.
    pub fn clock(&self) -> f32 {
        self.session.elapsed
    }

    /// True about `rate` times a second.
    pub fn now_and_then(&mut self, rate: f32) -> bool {
        self.fx.unit() < self.dt() * rate
    }

    pub fn lamp(&mut self, at: Vec3, reach: f32, colour: Vec3) {
        if let Some(stage) = self.stage.as_deref_mut() {
            stage.lamp(at, reach, colour);
        }
    }

    /// See [`Stage::make_room`].
    pub fn make_room(&mut self, at: Vec3, radius: f32) {
        if let Some(stage) = self.stage.as_deref_mut() {
            stage.make_room(at, radius);
        }
    }
}

/// The records of chips, then those of motes, on their way to the shaders.
#[derive(Resource)]
struct FxSheet {
    sheet: Sheet,
}

impl Carrier for FxSheet {
    fn sheet(&self) -> &Sheet {
        &self.sheet
    }
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct MoteMaterial {
    #[texture(
        0,
        sample_type = "float",
        filterable = false,
        visibility(vertex, fragment)
    )]
    rows: Handle<Image>,
    #[texture(
        1,
        sample_type = "float",
        filterable = false,
        visibility(vertex, fragment)
    )]
    sheet: Handle<Image>,
    #[texture(2)]
    #[sampler(3)]
    grain: Handle<Image>,
    #[texture(4)]
    #[sampler(5)]
    books: Handle<Image>,
}

impl Material for MoteMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/fx.wgsl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "shaders/fx.wgsl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// Quads for a quarter, half and all of the motes: the smallest that is enough is drawn.
#[derive(Resource)]
struct Quads([Handle<Mesh>; 4]);
const QUADS: [usize; 4] = [MOTES / 16, MOTES / 4, MOTES / 2, MOTES];

#[derive(Component)]
struct MoteLayer;

/// Corner and number of its record are all that a vertex knows.
fn quads(count: usize) -> Mesh {
    let corners = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
    let vertices: Vec<[f32; 3]> = (0..count)
        .flat_map(|i| corners.map(|[x, y]| [x, y, (chips::SLOTS + i) as f32]))
        .collect();
    let indices = (0..count as u16)
        .flat_map(|i| [0, 1, 2, 0, 2, 3].map(|k| i * 4 + k))
        .collect();
    Mesh::new(PrimitiveTopology::TriangleList, default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vertices)
        .with_inserted_indices(Indices::U16(indices))
}

fn build(
    mut commands: Commands,
    server: Res<AssetServer>,
    rows: Res<Rows>,
    sheet: Res<FxSheet>,
    mut needed: ResMut<Needed>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut motes: ResMut<Assets<MoteMaterial>>,
    mut solids: ResMut<Assets<chips::ChipMaterial>>,
) {
    let grain = server
        .load_builder()
        .with_settings(|settings: &mut ImageLoaderSettings| {
            settings.is_srgb = false;
            settings.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                address_mode_u: ImageAddressMode::Repeat,
                address_mode_v: ImageAddressMode::Repeat,
                ..ImageSamplerDescriptor::linear()
            });
        })
        .load("fx/grain.webp");
    let books = server
        .load_builder()
        .with_settings(|settings: &mut ImageLoaderSettings| {
            settings.is_srgb = false;
            settings.sampler = ImageSampler::linear();
        })
        .load("fx/books.webp");
    let pictures = [&grain, &books].map(|image: &Handle<Image>| image.clone().untyped());
    needed.0.insert("effects", pictures.to_vec());
    let meshes_of_motes = QUADS.map(|count| meshes.add(quads(count)));
    commands.spawn((
        Name::new("Motes"),
        MoteLayer,
        Mesh3d(meshes_of_motes[0].clone()),
        MeshMaterial3d(motes.add(MoteMaterial {
            rows: rows.image(),
            sheet: sheet.sheet.image.clone(),
            grain,
            books,
        })),
        NoFrustumCulling,
        NotShadowCaster,
    ));
    commands.insert_resource(Quads(meshes_of_motes));
    commands.spawn((
        Name::new("Chips"),
        Mesh3d(meshes.add(chips::mesh())),
        MeshMaterial3d(solids.add(chips::ChipMaterial {
            rows: rows.image(),
            sheet: sheet.sheet.image.clone(),
        })),
        NoFrustumCulling,
        NotShadowCaster,
    ));
}

/// Moves everything on and writes it down for the shaders: first the ground itself, then what lies
/// on it, then what covers, from the back to the front, then pure light, and over all of it what warns.
fn fly(
    time: Res<Time>,
    session: Option<Res<GameSession>>,
    mut fx: ResMut<Fx>,
    mut sheet: ResMut<FxSheet>,
    mut stage: Option<ResMut<Stage>>,
    quads: Option<Res<Quads>>,
    window: Option<Res<super::kit::Shape>>,
    mut layers: Query<&mut Mesh3d, With<MoteLayer>>,
    mut order: Local<Vec<(u8, f32, u32)>>,
) {
    let dt = if session.is_some_and(|session| session.still()) {
        0.0
    } else {
        time.delta_secs()
    };
    // a phone shows as many metres on fewer inches
    let scale = window.map_or(1.0, |shape| shape.pick(1.0, 1.35, 1.6));
    fx.call_tolls(dt, scale);
    fx.fires.retain_mut(|(_, age)| {
        *age += dt;
        *age < 0.5
    });
    fx.flares.retain_mut(|flare| {
        let left = 1.0 - flare.age / flare.life;
        flare.age += dt;
        if let Some(stage) = stage.as_deref_mut() {
            stage.lamp(flare.at, flare.reach, flare.colour * left * left);
        }
        flare.age < flare.life
    });
    let hero = fx.hero;
    let Fx {
        motes,
        brief,
        chips,
        brief_chips,
        caught,
        ..
    } = &mut *fx;
    motes.retain_mut(|mote| mote.fly(dt));
    *caught = 0;
    chips.retain_mut(|chip| {
        let stays = chip.fly(dt, hero);
        *caught += usize::from(!stays && chip.home.is_some());
        stays
    });
    order.clear();
    order.extend(motes.iter().chain(brief.iter()).enumerate().map(|(i, m)| {
        let layer = match m.shape {
            Shape::Danger | Shape::Strip | Shape::Cone => 4,
            Shape::Frozen | Shape::Burnt | Shape::Slime | Shape::Maw if m.flat => 0,
            _ if m.flat => 1,
            _ if m.cover > 0.0 => 2,
            _ => 3,
        };
        (layer, m.at.dot(LOOK), i as u32)
    }));
    order.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)));
    order.truncate(MOTES);
    let sheet = &mut sheet.sheet;
    for (slot, (_, _, i)) in order.iter().enumerate() {
        let i = *i as usize;
        let mote = motes.get(i).unwrap_or_else(|| &brief[i - motes.len()]);
        let slot = (chips::SLOTS + slot) * TEXELS;
        mote.write(&mut sheet.texels[slot..slot + TEXELS]);
    }
    let used = order.len();
    let shown = QUADS.iter().position(|count| used <= *count).unwrap_or(3);
    if let Some(quads) = quads
        && let Ok(mut layer) = layers.single_mut()
        && layer.0 != quads.0[shown]
    {
        layer.0 = quads.0[shown].clone();
    }
    let slots = |count: usize| (chips::SLOTS + count) * TEXELS;
    let unused = &mut sheet.texels[slots(used)..slots(QUADS[shown])];
    for texels in unused.as_chunks_mut::<TEXELS>().0 {
        texels[3].w = 0.0;
    }
    chips::write(
        chips.iter().chain(brief_chips.iter()),
        &mut sheet.texels[..slots(0)],
    );
    sheet.filled = (chips::SLOTS + QUADS[shown]) / ACROSS;
    brief.clear();
    brief_chips.clear();
}

/// The ground is darker where somebody stands, in the shade too.
fn stand(mut fx: ResMut<Fx>, figures: Query<(&Figure, &Transform, &InheritedVisibility)>) {
    /// metres above the ground at which nothing of it is left
    const HIGH: f32 = 2.5;
    for (figure, transform, seen) in &figures {
        let at = transform.translation;
        let ground = super::road_collision::ground(at);
        let dark = 0.8 * (1.0 - (at.y - ground) / HIGH) * figure.solid();
        if !seen.get() || dark <= 0.02 {
            continue;
        }
        let along = figure.direction();
        let along = Vec3::new(along.x, 0.0, along.y) * figure.tall;
        // the fallen lie on their back
        let (back, long) = if figure.fallen() {
            (0.3, 0.55)
        } else {
            (0.0, 0.3)
        };
        fx.show(Mote {
            wide: along * long,
            high: along.cross(Vec3::Y) * 0.3,
            front: 0.03,
            ..Mote::flat(Shape::Shade, at.with_y(ground) - along * back, 1.0)
                .colour(Vec3::new(0.012, 0.010, 0.030))
                .cover(1.0)
                .alpha(dark)
        });
    }
}

/// Whoever draws something for one frame does it here: the figures have their poses by then.
#[derive(SystemSet, Clone, Debug, Hash, PartialEq, Eq)]
pub struct Show;

/// Everything moves on, and what was shown for this frame only is forgotten.
#[derive(SystemSet, Clone, Debug, Hash, PartialEq, Eq)]
pub struct Fly;

pub fn plugin(app: &mut App) {
    let sheet = Sheet::new(
        app.world_mut(),
        ACROSS * TEXELS,
        (MOTES + chips::SLOTS) / ACROSS,
    );
    app.insert_resource(FxSheet { sheet })
        .init_resource::<Fx>()
        .init_resource::<Needed>()
        .add_plugins((
            MaterialPlugin::<MoteMaterial>::default(),
            MaterialPlugin::<chips::ChipMaterial>::default(),
        ))
        .configure_sets(PostUpdate, Show.after(super::figures::Animate))
        .add_systems(Startup, build)
        .add_systems(
            PostUpdate,
            (
                stand.in_set(Show),
                fly.in_set(Fly)
                    .after(Show)
                    .before(super::stage::Light)
                    .before(TransformSystems::Propagate),
            ),
        );
    carry::<FxSheet>(app);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mote_waits_flies_and_dies() {
        let mut mote = Mote::new(Shape::Glow, Vec3::ZERO, 1.0)
            .life(0.5)
            .wait(0.2)
            .going(Vec3::X * 2.0, 0.0);
        let mut texels = [Vec4::ZERO; TEXELS];
        mote.write(&mut texels);
        assert_eq!(texels[3].w, 0.0, "not yet seen");
        for _ in 0..3 {
            assert!(mote.fly(0.1));
        }
        mote.write(&mut texels);
        assert!(texels[3].w > 0.9 && mote.at.x > 0.0);
        assert!(!(0..5).all(|_| mote.fly(0.1)));
    }

    #[test]
    fn a_turn_keeps_the_size() {
        let (wide, high) = turn(RIGHT * 2.0, UP * 0.5, 1.1);
        assert!((wide.length() - 2.0).abs() < 1e-4 && (high.length() - 0.5).abs() < 1e-4);
        assert!(wide.dot(high).abs() < 1e-4);
    }

    #[test]
    fn its_dice_are_even() {
        let mut fx = Fx::default();
        let throws: Vec<f32> = (0..4000).map(|_| fx.unit()).collect();
        let mean = throws.iter().sum::<f32>() / 4000.0;
        assert!((mean - 0.5).abs() < 0.03, "{mean}");
        assert!(throws.iter().all(|x| (0.0..=1.0).contains(x)));
    }
}
