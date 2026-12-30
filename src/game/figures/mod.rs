//! Everybody on the battlefield: heroes, summons, monsters. A figure is one entity with a mesh;
//! its bones are worked out here and handed to the shader through a texture, so a horde of one
//! kind is a single draw call. The game moves the entity and sets wishes on its [`Figure`].
mod act;
pub mod cast;
mod file;
mod pose;
mod rows;

pub use act::{Figure, Marks, yaw_of};
pub use rows::Rows;

use super::{asset_readiness::Needed, resources::GameSession, stage::Stage};
use bevy::{
    camera::{primitives::Aabb, visibility::NoFrustumCulling},
    light::NotShadowCaster,
    math::Affine3A,
    mesh::{MeshTag, MeshVertexBufferLayoutRef},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    platform::collections::HashMap,
    prelude::*,
    render::render_resource::{
        AsBindGroup, CompareFunction, RenderPipelineDescriptor, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};
use file::{FigureLoader, FigureModel, JOINTS, Moves, MovesLoader, NORMAL, UV, WEIGHTS};
use pose::{Binding, MAX_BONES};

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct FigureMaterial {
    #[texture(
        0,
        sample_type = "float",
        filterable = false,
        visibility(vertex, fragment)
    )]
    pub rows: Handle<Image>,
    #[texture(1)]
    #[sampler(2)]
    pub skin: Handle<Image>,
}

impl Material for FigureMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/figure.wgsl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "shaders/figure.wgsl".into()
    }
    fn prepass_vertex_shader() -> ShaderRef {
        "shaders/figure_shadow.wgsl".into()
    }
    /// Bodies dissolve; and only materials that may discard keep their textures in the shadow pass,
    /// where the bones are needed.
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Mask(0.5)
    }
    fn enable_prepass() -> bool {
        false
    }
    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        lay_out(descriptor, layout)
    }
}

fn lay_out(
    descriptor: &mut RenderPipelineDescriptor,
    layout: &MeshVertexBufferLayoutRef,
) -> Result<(), SpecializedMeshPipelineError> {
    descriptor.vertex.buffers = vec![layout.0.get_layout(&[
        Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
        NORMAL.at_shader_location(1),
        UV.at_shader_location(2),
        JOINTS.at_shader_location(3),
        WEIGHTS.at_shader_location(4),
    ])?];
    Ok(())
}

/// Draws a body only where something hides it.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct VeilMaterial {
    #[texture(
        0,
        sample_type = "float",
        filterable = false,
        visibility(vertex, fragment)
    )]
    rows: Handle<Image>,
    #[texture(1)]
    #[sampler(2)]
    skin: Handle<Image>,
}

impl Material for VeilMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/figure_veil.wgsl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "shaders/figure_veil.wgsl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
    /// After everything else.
    fn depth_bias(&self) -> f32 {
        100.0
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
        layout: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(depth) = &mut descriptor.depth_stencil {
            depth.depth_compare = Some(CompareFunction::Less);
            depth.depth_write_enabled = Some(true);
        }
        lay_out(descriptor, layout)
    }
}

/// It shines through whatever stands in front of it.
#[derive(Component)]
pub struct NeverLost;

#[derive(Component)]
struct Veil;

fn weave(mut commands: Commands, mut veils: ResMut<Assets<VeilMaterial>>, rows: Res<Rows>) {
    commands.spawn((
        Name::new("Shape of the hero behind walls"),
        Veil,
        Mesh3d::default(),
        MeshMaterial3d(veils.add(VeilMaterial {
            rows: rows.image(),
            skin: Handle::default(),
        })),
        MeshTag(0),
        Visibility::Hidden,
        NoFrustumCulling,
        NotShadowCaster,
    ));
}

type Wearer = (With<NeverLost>, Without<Veil>);

/// The veil has the body, the skin and the row of whoever wears it.
fn veil(
    wearers: Query<
        (
            &Figure,
            &Mesh3d,
            &MeshMaterial3d<FigureMaterial>,
            &MeshTag,
            &InheritedVisibility,
        ),
        Wearer,
    >,
    mut veils: Query<
        (
            &mut Mesh3d,
            &MeshMaterial3d<VeilMaterial>,
            &mut MeshTag,
            &mut Visibility,
        ),
        With<Veil>,
    >,
    skins: Res<Assets<FigureMaterial>>,
    mut cloths: ResMut<Assets<VeilMaterial>>,
) {
    let Ok((mut mesh, cloth, mut tag, mut seen)) = veils.single_mut() else {
        return;
    };
    let wearer = wearers
        .single()
        .ok()
        .filter(|(figure, .., seen)| seen.get() && !figure.fallen());
    seen.set_if_neq(match wearer {
        Some(_) => Visibility::Visible,
        None => Visibility::Hidden,
    });
    if let Some((_, own_mesh, own_skin, own_tag, _)) = wearer {
        if mesh.0 != own_mesh.0
            && let (Some(own), Some(mut cloth)) = (skins.get(own_skin), cloths.get_mut(cloth))
        {
            mesh.0 = own_mesh.0.clone();
            cloth.skin = own.skin.clone();
        }
        if tag.0 != own_tag.0 {
            tag.0 = own_tag.0;
        }
    }
}

/// Files of the looks that were asked for.
#[derive(Resource, Default)]
pub struct Wardrobe {
    people: Handle<Moves>,
    clothes: HashMap<&'static str, Clothes>,
}

struct Clothes {
    model: Handle<FigureModel>,
    material: Handle<FigureMaterial>,
    binding: Option<Binding>,
}

/// Loads looks before they are needed.
#[derive(bevy::ecs::system::SystemParam)]
pub struct Tailor<'w> {
    wardrobe: ResMut<'w, Wardrobe>,
    materials: ResMut<'w, Assets<FigureMaterial>>,
    models: Res<'w, Assets<FigureModel>>,
    moves: Res<'w, Assets<Moves>>,
    server: Res<'w, AssetServer>,
    rows: Res<'w, Rows>,
}

impl Tailor<'_> {
    pub fn prepare(&mut self, look: &'static cast::Look) {
        if self.wardrobe.people == Handle::default() {
            self.wardrobe.people = self.server.load("figures/human.clips");
        }
        self.wardrobe
            .clothes
            .entry(look.name)
            .or_insert_with(|| Clothes {
                model: self.server.load(format!("figures/{}.fig", look.body)),
                material: self.materials.add(FigureMaterial {
                    rows: self.rows.image(),
                    skin: self.server.load(format!("figures/{}.mips.webp", look.body)),
                }),
                binding: None,
            });
    }

    /// Whether a figure of this look could be drawn now.
    pub fn ready(&self, look: &'static cast::Look) -> bool {
        self.moves.contains(&self.wardrobe.people)
            && self
                .wardrobe
                .clothes
                .get(look.name)
                .is_some_and(|clothes| self.models.contains(&clothes.model))
    }
}

/// Everybody of the cast may enter at any time.
fn invite(mut tailor: Tailor, mut needed: ResMut<Needed>) {
    for look in cast::CAST {
        tailor.prepare(look);
    }
    let Wardrobe { people, clothes } = &*tailor.wardrobe;
    let skins = clothes
        .values()
        .filter_map(|clothes| tailor.materials.get(&clothes.material))
        .map(|material| material.skin.clone().untyped());
    let models = clothes
        .values()
        .map(|clothes| clothes.model.clone().untyped());
    needed.0.insert(
        "figures",
        skins
            .chain(models)
            .chain([people.clone().untyped()])
            .collect(),
    );
}

/// Gives a new figure its mesh and a row in the texture as soon as its files are there, and other
/// clothes to one that has become somebody else.
fn dress(
    mut commands: Commands,
    mut tailor: Tailor,
    figures: Query<(Entity, &Figure, Option<&Dressed>)>,
    mut taken: ResMut<Taken>,
) {
    for (entity, figure, dressed) in &figures {
        if dressed.is_some_and(|dressed| dressed.0 == figure.look.name) {
            continue;
        }
        tailor.prepare(figure.look);
        if !tailor.ready(figure.look) {
            continue;
        }
        let clothes = &tailor.wardrobe.clothes[figure.look.name];
        let Some(model) = tailor.models.get(&clothes.model) else {
            continue;
        };
        if dressed.is_none() {
            let Some(row) = taken.0.pop() else {
                break;
            };
            commands.entity(entity).insert(MeshTag(row));
        }
        let half = figure.tall * 0.9;
        commands.entity(entity).insert((
            Dressed(figure.look.name),
            Mesh3d(model.mesh.clone()),
            MeshMaterial3d(clothes.material.clone()),
            Aabb::from_min_max(
                Vec3::new(-half, -0.2, -half),
                Vec3::new(half, figure.tall * 1.4, half),
            ),
        ));
    }
}

/// The look whose mesh it wears.
#[derive(Component)]
struct Dressed(&'static str);

/// Free rows, taken here so that dressing does not have to write the texture.
#[derive(Resource, Default)]
struct Taken(Vec<u32>);

fn reserve(mut rows: ResMut<Rows>, mut taken: ResMut<Taken>) {
    while taken.0.len() < 32
        && let Some(row) = rows.take()
    {
        taken.0.insert(0, row);
    }
}

fn undress(
    remove: On<Remove, MeshTag>,
    tags: Query<&MeshTag, With<Figure>>,
    mut rows: ResMut<Rows>,
) {
    if let Ok(tag) = tags.get(remove.entity) {
        rows.give_back(tag.0);
    }
}

fn animate(
    time: Res<Time>,
    session: Option<Res<GameSession>>,
    stage: Option<Res<Stage>>,
    models: Res<Assets<FigureModel>>,
    library: Res<Assets<Moves>>,
    mut wardrobe: ResMut<Wardrobe>,
    mut rows: ResMut<Rows>,
    mut figures: Query<(&mut Figure, &Transform, &MeshTag)>,
) {
    // a pause stops everybody; before the first second there is nothing to stop yet
    let paused = session.is_some_and(|session| session.still() && session.elapsed > 0.0);
    let dt = if paused { 0.0 } else { time.delta_secs() };
    let Wardrobe { people, clothes } = &mut *wardrobe;
    let mut skin = [Affine3A::IDENTITY; MAX_BONES];
    for (mut figure, transform, tag) in &mut figures {
        let Some(clothes) = clothes.get_mut(figure.look.name) else {
            continue;
        };
        let Some(model) = models.get(&clothes.model) else {
            continue;
        };
        let Some(moves) = model.moves.as_ref().or_else(|| library.get(&*people)) else {
            continue;
        };
        let binding = clothes
            .binding
            .get_or_insert_with(|| Binding::new(model, moves));
        let here = transform.translation;
        figure.step(here, dt, moves);
        figure.pose(here, model, moves, binding, &mut skin);
        rows.set_bones(tag.0, &skin[..model.bones.len()]);
        let state = &mut rows.row(tag.0)[..rows::STATE];
        state[0] = figure.flash;
        state[1] = figure.marked;
        state[2] = Vec4::new(figure.dissolve, figure.ghost, figure.glow, figure.seed);
        state[3] = figure.edge;
        state[4] = here.extend(figure.tall);
        state[5] = Vec4::from(figure.look.dye);
        let sun = stage.as_ref().map_or(1.0, |stage| stage.place.sun(here));
        state[6] = Vec4::new(sun, 0.0, 0.0, 0.0);
    }
}

/// A body whose owner is already gone from the game.
#[derive(Component)]
pub struct Corpse;

fn bury(mut commands: Commands, corpses: Query<(Entity, &Figure), With<Corpse>>) {
    for (entity, figure) in &corpses {
        if figure.gone() {
            commands.entity(entity).despawn();
        }
    }
}

#[derive(SystemSet, Clone, Debug, Hash, PartialEq, Eq)]
pub struct Animate;

pub fn plugin(app: &mut App) {
    app.add_plugins((
        MaterialPlugin::<FigureMaterial>::default(),
        MaterialPlugin::<VeilMaterial>::default(),
        rows::plugin,
    ))
    .init_asset::<FigureModel>()
    .init_asset::<Moves>()
    .init_asset_loader::<FigureLoader>()
    .init_asset_loader::<MovesLoader>()
    .init_resource::<Wardrobe>()
    .init_resource::<Taken>()
    .init_resource::<Needed>()
    .add_observer(undress)
    .add_systems(Startup, (invite, weave))
    .add_systems(
        PostUpdate,
        (reserve, dress, animate, veil, bury)
            .chain()
            .in_set(Animate)
            .before(TransformSystems::Propagate),
    );
}
