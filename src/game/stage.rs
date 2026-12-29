//! The battlefield: a painting of a real place, seen from one fixed angle. The painting knows the
//! height of each of its pixels, so figures stand in it, throw shadows on it and disappear behind
//! its walls. `tools/world` makes these files; the numbers here come from the same layout that was
//! painted, so what blocks in the picture is what blocks in the rules.
use super::{
    AssetReadinessInputSet, CampaignMenu, CampaignRun,
    asset_readiness::Needed,
    campaign::{self, CHAPTER_COUNT},
    figures::Rows,
    resources::GameSession,
};
use bevy::{
    camera::visibility::NoFrustumCulling,
    image::ImageLoaderSettings,
    light::{CascadeShadowConfigBuilder, NotShadowCaster},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
};
use serde::{Deserialize, Deserializer};

/// The one angle from which every place is painted (`tools/world/view.py`): what runs to the right
/// and up in the picture, and into it.
pub const RIGHT: Vec3 = Vec3::new(0.866_025_4, 0.0, -0.5);
pub const UP: Vec3 = Vec3::new(-0.334_565_3, 0.743_144_8, -0.579_484);
pub const LOOK: Vec3 = Vec3::new(-0.371_572_4, -0.669_130_6, -0.643_582_3);

fn vector<'de, D, V, const N: usize>(source: D) -> Result<V, D::Error>
where
    D: Deserializer<'de>,
    [f32; N]: Deserialize<'de>,
    V: From<[f32; N]>,
{
    <[f32; N]>::deserialize(source).map(V::from)
}

#[derive(Deserialize, Clone, Debug)]
pub struct Place {
    /// Metres that the whole painting shows.
    #[serde(deserialize_with = "vector")]
    pub size: Vec2,
    #[serde(deserialize_with = "vector")]
    pub centre: Vec3,
    #[serde(deserialize_with = "vector")]
    pub right: Vec3,
    #[serde(deserialize_with = "vector")]
    pub up: Vec3,
    #[serde(deserialize_with = "vector")]
    pub look: Vec3,
    /// Towards the key light.
    #[serde(deserialize_with = "vector")]
    pub key: Vec3,
    pub lamps: Vec<PlaceLamp>,
    /// Where the leaders of the camps sleep: x, z.
    pub lairs: Vec<[f32; 2]>,
    lane: LaneLight,
    pub light: PlaceLight,
    gate: GateCorner,
}

#[derive(Deserialize, Clone, Debug)]
pub struct PlaceLamp {
    #[serde(deserialize_with = "vector")]
    pub at: Vec3,
    pub kind: String,
    #[serde(deserialize_with = "vector")]
    pub colour: Vec3,
}

#[derive(Deserialize, Clone, Debug)]
struct LaneLight {
    x: f32,
    z: f32,
    step: f32,
    wide: usize,
    lit: String,
}

/// Linear colours; `w` is a strength.
#[derive(Deserialize, Clone, Debug)]
pub struct PlaceLight {
    #[serde(deserialize_with = "vector")]
    pub key: Vec4,
    #[serde(deserialize_with = "vector")]
    pub sky: Vec3,
    #[serde(deserialize_with = "vector")]
    pub ground: Vec3,
    #[serde(deserialize_with = "vector")]
    pub rim: Vec4,
    /// What is left of the painting's colours in a shadow.
    #[serde(deserialize_with = "vector")]
    pub shade: Vec3,
    #[serde(deserialize_with = "vector")]
    pub mist: Vec4,
    pub clouds: f32,
    pub wind: f32,
    /// How pale the ground is, 0..1: on pale ground spells are laid on like paint.
    pub glare: f32,
    pub air: Air,
}

/// What drifts through the picture.
#[derive(Deserialize, Clone, Copy, Debug)]
pub struct Air {
    pub drift: Drift,
    #[serde(deserialize_with = "vector")]
    pub colour: Vec3,
    /// How many of them come in a second.
    pub rate: f32,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Drift {
    Leaves,
    Snow,
    Embers,
    Dust,
}

#[derive(Deserialize, Clone, Debug)]
struct GateCorner {
    #[serde(rename = "box", deserialize_with = "vector")]
    corner: Vec4,
    slots: Vec<[f32; 2]>,
}

/// What the painter wrote about the gates of `campaign::PLACES`.
const PLACES: [&str; CHAPTER_COUNT] = [
    include_str!("../../assets/places/dawn_pass/place.json"),
    include_str!("../../assets/places/tidal_causeway/place.json"),
    include_str!("../../assets/places/ember_foundry/place.json"),
    include_str!("../../assets/places/frozen_bridge/place.json"),
    include_str!("../../assets/places/green_cloister/place.json"),
    include_str!("../../assets/places/rift_citadel/place.json"),
];

impl Place {
    pub fn of_chapter(chapter: usize) -> (&'static str, Self) {
        let place =
            serde_json::from_str(PLACES[chapter]).expect("place files are checked by a test");
        (campaign::PLACES[chapter], place)
    }

    /// How much of the key light reaches somebody at this spot, 0..1.
    pub fn sun(&self, at: Vec3) -> f32 {
        let lane = &self.lane;
        let tall = lane.lit.len() / lane.wide;
        let x = ((at.x - lane.x) / lane.step).clamp(0.0, lane.wide as f32 - 1.001);
        let z = ((at.z - lane.z) / lane.step).clamp(0.0, tall as f32 - 1.001);
        let lit = |i: usize, j: usize| {
            let digit = lane.lit.as_bytes()[j * lane.wide + i] as char;
            digit.to_digit(16).unwrap_or(15) as f32 / 15.0
        };
        let (i, j) = (x as usize, z as usize);
        lit(i, j)
            .lerp(lit(i + 1, j), x.fract())
            .lerp(lit(i, j + 1).lerp(lit(i + 1, j + 1), x.fract()), z.fract())
    }
}

/// A light that lives for one frame; whoever burns adds it again.
#[derive(Clone, Copy, Debug)]
pub struct Lamp {
    pub at: Vec3,
    pub reach: f32,
    pub colour: Vec3,
}

/// The gate at which the expedition fights.
#[derive(Resource)]
pub struct Stage {
    pub place: Place,
    lamps: Vec<Lamp>,
    /// Around whom smoke makes room in this frame: middle, radius.
    rooms: Vec<Vec4>,
}

impl Default for Stage {
    fn default() -> Self {
        Self::of(Place::of_chapter(0).1)
    }
}

/// The painting of the gate of this chapter, and the light that throws the shadows on it.
#[derive(Component)]
struct Plate(usize);

const MAX_LAMPS: usize = 14;
/// The hero and a boss.
const MAX_ROOMS: usize = 2;
/// Where they stand in the row, behind the lamps.
const ROOMS: usize = 8 + MAX_LAMPS * 2;

impl Stage {
    pub fn of(place: Place) -> Self {
        Self {
            place,
            lamps: Vec::new(),
            rooms: Vec::new(),
        }
    }

    pub fn lamp(&mut self, at: Vec3, reach: f32, colour: Vec3) {
        self.lamps.push(Lamp { at, reach, colour });
    }

    /// Smoke and fire get out of the way of somebody who has to be seen, for one frame.
    pub fn make_room(&mut self, at: Vec3, radius: f32) {
        self.rooms.push(at.extend(radius));
    }
}

/// How sound the gate looks.
#[derive(Resource, Default)]
struct GateLook {
    before: usize,
    now: usize,
    mix: f32,
}

#[derive(Clone, Copy, ShaderType, Debug)]
struct PlateFrame {
    centre: Vec4,
    right: Vec4,
    up: Vec4,
    look: Vec4,
    corner: Vec4,
    gate: Vec4,
    slots: [Vec4; 2],
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct PlateMaterial {
    #[texture(
        0,
        sample_type = "float",
        filterable = false,
        visibility(vertex, fragment)
    )]
    rows: Handle<Image>,
    #[uniform(1)]
    frame: PlateFrame,
    #[texture(2)]
    #[sampler(3)]
    paint: Handle<Image>,
    #[texture(4)]
    gate: Handle<Image>,
    #[texture(5, sample_type = "float", filterable = false)]
    height: Handle<Image>,
    #[texture(6)]
    aux: Handle<Image>,
}

impl Material for PlateMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/plate.wgsl".into()
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
}

fn numbers(server: &AssetServer, path: String) -> Handle<Image> {
    server
        .load_builder()
        .with_settings(|settings: &mut ImageLoaderSettings| settings.is_srgb = false)
        .load(path)
}

/// Lays out the gate of the expedition when it is another one than before. Nothing is fetched
/// while the player is still choosing.
#[expect(clippy::too_many_arguments, reason = "everything a place is made of")]
fn lay_out(
    mut commands: Commands,
    server: Res<AssetServer>,
    rows: Res<Rows>,
    menu: Option<Res<CampaignMenu>>,
    run: Option<Res<CampaignRun>>,
    plates: Query<(Entity, &Plate)>,
    mut needed: ResMut<Needed>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<PlateMaterial>>,
) {
    let chapter = run.map_or(0, |run| run.stage);
    if menu.is_some_and(|menu| menu.0) || plates.iter().any(|(_, plate)| plate.0 == chapter) {
        return;
    }
    for (old, _) in &plates {
        commands.entity(old).despawn();
    }
    let (name, place) = Place::of_chapter(chapter);
    let file = |what: &str| format!("places/{name}/{what}");
    let paint: Handle<Image> = server.load(file("plate.mips.webp"));
    let gate: Handle<Image> = server.load(file("gate.mips.webp"));
    let height = numbers(&server, file("height.webp"));
    let aux = numbers(&server, file("aux.webp"));
    let pictures = [&paint, &gate, &height, &aux].map(|image| image.clone().untyped());
    needed.0.insert("place", pictures.to_vec());
    let slot = |i: usize| Vec2::from(place.gate.slots.get(i).copied().unwrap_or_default());
    let frame = PlateFrame {
        centre: place.centre.extend(0.0),
        right: place.right.extend(place.size.x),
        up: place.up.extend(place.size.y),
        look: place.look.extend(0.0),
        corner: place.gate.corner,
        gate: Vec4::new(0.0, 0.0, 1.0, place.gate.slots.len() as f32),
        slots: [
            Vec4::from((slot(0), slot(1))),
            Vec4::from((slot(2), Vec2::ZERO)),
        ],
    };
    commands.spawn((
        Name::new("Painted battlefield"),
        Plate(chapter),
        Mesh3d(meshes.add(Rectangle::from_size(place.size))),
        MeshMaterial3d(materials.add(PlateMaterial {
            rows: rows.image(),
            frame,
            paint,
            gate,
            height,
            aux,
        })),
        Transform::from_translation(place.centre).looking_to(place.look, place.up),
        NoFrustumCulling,
        NotShadowCaster,
    ));
    // its colour comes from `Stage`: this light only draws the shadows
    commands.spawn((
        Plate(chapter),
        DirectionalLight {
            shadow_maps_enabled: true,
            shadow_depth_bias: 0.04,
            shadow_normal_bias: 1.0,
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: 1,
            minimum_distance: CAMERA_DISTANCE - 24.0,
            maximum_distance: CAMERA_DISTANCE + 24.0,
            ..default()
        }
        .build(),
        Transform::default().looking_to(-place.key, Vec3::Y),
    ));
    commands.insert_resource(Stage::of(place));
}

/// How far the camera stands from the middle of the painting.
pub const CAMERA_DISTANCE: f32 = 60.0;

/// Writes the light of the place into the row that all shaders read.
fn shine(time: Res<Time>, mut stage: ResMut<Stage>, mut rows: ResMut<Rows>) {
    let Stage {
        place,
        lamps,
        rooms,
    } = &mut *stage;
    let light = &place.light;
    let now = time.elapsed_secs();
    for (i, lamp) in place.lamps.iter().enumerate() {
        // the painting has their steady light; the flicker is added
        let beat = (now * 7.3 + i as f32 * 2.1).sin() * (now * 4.1 + i as f32).sin() * 0.5 + 0.5;
        let reach = if lamp.kind == "glow" { 4.5 } else { 3.2 };
        lamps.push(Lamp {
            at: lamp.at,
            reach,
            colour: lamp.colour * 0.22 * beat,
        });
    }
    let power = |lamp: &Lamp| lamp.colour.max_element() * lamp.reach;
    lamps.sort_by(|a, b| power(b).total_cmp(&power(a)));
    lamps.truncate(MAX_LAMPS);
    let row = rows.row(0);
    row[0] = place.key.extend(light.key.w);
    row[1] = light.key;
    row[2] = light.sky.extend(light.wind);
    row[3] = light.ground.extend(light.clouds);
    row[4] = light.rim;
    row[5] = light.shade.extend(light.glare);
    row[6] = Vec4::new(lamps.len() as f32, 0.0, 0.0, 0.0);
    row[7] = light.mist;
    for (texels, lamp) in row[8..].as_chunks_mut::<2>().0.iter_mut().zip(lamps.iter()) {
        *texels = [lamp.at.extend(lamp.reach), lamp.colour.extend(0.0)];
    }
    lamps.clear();
    rooms.resize(MAX_ROOMS, Vec4::ZERO);
    row[ROOMS..ROOMS + MAX_ROOMS].copy_from_slice(rooms);
    rooms.clear();
}

/// The gate shows how much it has left.
fn wear_gate(
    time: Res<Time>,
    session: Res<GameSession>,
    mut look: ResMut<GateLook>,
    mut materials: ResMut<Assets<PlateMaterial>>,
) {
    let state = gate_state(&session);
    if state != look.now {
        look.before = look.now;
        look.now = state;
        look.mix = 0.0;
    }
    if look.mix < 1.0 {
        look.mix = (look.mix + time.delta_secs() / 0.35).min(1.0);
        for (_, material) in materials.iter_mut() {
            material.frame.gate = Vec4::new(
                look.before as f32,
                look.now as f32,
                look.mix,
                material.frame.gate.w,
            );
        }
    }
}

/// 0 whole, 1 cracked, 2 broken, 3 fallen.
pub fn gate_state(session: &GameSession) -> usize {
    let left = session.core_hp / session.core_max_hp.max(1.0);
    if session.gate_revive_remaining > 0.0 || left <= 0.0 {
        3
    } else if left < 0.34 {
        2
    } else if left < 0.67 {
        1
    } else {
        0
    }
}

/// The light of this frame is written down; nobody can add a lamp any more.
#[derive(SystemSet, Clone, Debug, Hash, PartialEq, Eq)]
pub struct Light;

pub fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<PlateMaterial>::default())
        .init_asset_loader::<super::mips::MipsLoader>()
        .init_resource::<GateLook>()
        .init_resource::<Needed>()
        .init_resource::<Stage>()
        .add_systems(PreUpdate, lay_out.before(AssetReadinessInputSet))
        .add_systems(
            PostUpdate,
            (wear_gate, shine)
                .chain()
                .in_set(Light)
                .after(super::figures::Animate)
                .before(TransformSystems::Propagate),
        );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_place_can_be_read_and_shows_the_whole_lane() {
        for chapter in 0..PLACES.len() {
            let (name, place) = Place::of_chapter(chapter);
            assert_eq!(place.lairs.len(), 3, "{name}");
            for (of_place, fixed) in [(place.right, RIGHT), (place.up, UP), (place.look, LOOK)] {
                assert!(
                    of_place.distance(fixed) < 1e-3,
                    "{name} is seen from elsewhere"
                );
            }
            let seen = |at: Vec3| {
                let d = at - place.centre;
                Vec2::new(d.dot(place.right), d.dot(place.up)).abs() * 2.0
            };
            for x in [super::super::resources::GATE_POSITION.x, 14.0] {
                for z in [-4.4, 4.4] {
                    let at = seen(Vec3::new(x, 0.0, z));
                    assert!(at.cmplt(place.size).all(), "{name}: {x} {z} is not in it");
                }
            }
        }
    }
}
