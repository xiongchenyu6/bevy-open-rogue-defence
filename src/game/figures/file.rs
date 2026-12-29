//! Reader of the figure files written by `tools/cast/fig.py`: a `.fig` holds mesh and skeleton,
//! and creatures carry their own clips in it; `human.clips` holds the clips all people share.
use bevy::{
    asset::{AssetLoader, LoadContext, RenderAssetUsages, io::Reader},
    math::Affine3A,
    mesh::{Indices, MeshVertexAttribute, PrimitiveTopology, VertexAttributeValues, VertexFormat},
    prelude::*,
};
use serde::Deserialize;
use std::collections::HashMap;

pub const NORMAL: MeshVertexAttribute =
    MeshVertexAttribute::new("FigureNormal", 0x0f19_0001, VertexFormat::Snorm8x4);
pub const UV: MeshVertexAttribute =
    MeshVertexAttribute::new("FigureUv", 0x0f19_0002, VertexFormat::Unorm16x2);
pub const JOINTS: MeshVertexAttribute =
    MeshVertexAttribute::new("FigureJoints", 0x0f19_0003, VertexFormat::Uint8x4);
pub const WEIGHTS: MeshVertexAttribute =
    MeshVertexAttribute::new("FigureWeights", 0x0f19_0004, VertexFormat::Unorm8x4);

#[derive(Deserialize)]
struct Head {
    bones: Vec<String>,
    #[serde(default)]
    parent: Vec<i16>,
    /// The farthest coordinate of the mesh.
    #[serde(default)]
    span: f32,
    #[serde(default)]
    tall: f32,
    #[serde(default)]
    mover: usize,
    #[serde(default)]
    clips: Vec<Clip>,
    #[serde(default)]
    tips: Vec<(usize, [f32; 3])>,
    views: HashMap<String, (usize, usize)>,
}

/// One move: a run of frames at 30 per second.
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct Clip {
    pub name: String,
    pub first: usize,
    pub frames: usize,
    #[serde(rename = "loop")]
    pub looped: bool,
    /// Metres per second that a walking cycle covers at its own speed and size.
    #[serde(default)]
    pub pace: f32,
    /// The moment a blow lands, in seconds.
    #[serde(default)]
    pub hit: f32,
}

impl Clip {
    pub const RATE: f32 = 30.0;

    pub fn seconds(&self) -> f32 {
        (self.frames.saturating_sub(1)).max(1) as f32 / Self::RATE
    }
}

#[derive(Asset, TypePath, Default)]
pub struct Moves {
    pub bones: Vec<String>,
    /// The bone that also travels: hips of people, root of creatures.
    pub mover: usize,
    pub clips: Vec<Clip>,
    pub turns: Vec<[i16; 4]>,
    pub shifts: Vec<Vec3>,
}

impl Moves {
    pub fn find(&self, name: &str) -> Option<usize> {
        self.clips.iter().position(|clip| clip.name == name)
    }
}

pub struct Bone {
    pub name: String,
    pub parent: Option<usize>,
    pub turn: Quat,
    pub shift: Vec3,
    /// From the model at rest into the bone.
    pub inverse: Affine3A,
}

#[derive(Asset, TypePath)]
pub struct FigureModel {
    pub mesh: Handle<Mesh>,
    pub bones: Vec<Bone>,
    /// Everything above the first bone.
    pub above: Affine3A,
    pub tall: f32,
    /// Ends of the weapons: bone and position in its frame.
    pub tips: Vec<(usize, Vec3)>,
    /// Clips of its own; without them it plays those shared by all people.
    pub moves: Option<Moves>,
}

impl FigureModel {
    pub fn bone(&self, name: &str) -> Option<usize> {
        self.bones.iter().position(|bone| bone.name == name)
    }
}

struct Parts<'a> {
    head: Head,
    blob: &'a [u8],
}

impl<'a> Parts<'a> {
    fn open(bytes: &'a [u8]) -> Result<Self, String> {
        if bytes.len() < 8 || &bytes[..4] != b"RCFG" {
            return Err("not a figure file".into());
        }
        let size = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
        let head = bytes.get(8..8 + size).ok_or("cut off in the head")?;
        Ok(Self {
            head: serde_json::from_slice(head).map_err(|error| error.to_string())?,
            blob: &bytes[8 + size..],
        })
    }

    /// Values of a view, `N` bytes each.
    fn each<const N: usize, T>(
        &self,
        name: &str,
        make: impl Fn([u8; N]) -> T,
    ) -> Result<Vec<T>, String> {
        let (at, count) = *self.head.views.get(name).ok_or(format!("no {name}"))?;
        let bytes = self
            .blob
            .get(at..at + count * N)
            .ok_or(format!("{name} is cut off"))?;
        Ok(bytes
            .as_chunks::<N>()
            .0
            .iter()
            .map(|chunk| make(*chunk))
            .collect())
    }

    fn floats<const N: usize>(&self, name: &str) -> Result<Vec<[f32; N]>, String> {
        Ok(group(&self.each::<4, f32>(name, f32::from_le_bytes)?))
    }

    fn moves(&self) -> Result<Moves, String> {
        Ok(Moves {
            bones: self.head.bones.clone(),
            mover: self.head.mover,
            clips: self.head.clips.clone(),
            turns: group(&self.each::<2, i16>("clip_q", i16::from_le_bytes)?),
            shifts: self
                .floats::<3>("clip_p")?
                .into_iter()
                .map(Vec3::from)
                .collect(),
        })
    }
}

fn group<const N: usize, T: Copy>(values: &[T]) -> Vec<[T; N]> {
    values.as_chunks::<N>().0.to_vec()
}

fn affine(rows: [f32; 12]) -> Affine3A {
    let r = |i: usize| Vec3::new(rows[i], rows[i + 4], rows[i + 8]);
    Affine3A::from_mat3_translation(Mat3::from_cols(r(0), r(1), r(2)), r(3))
}

fn figure(bytes: &[u8], keep: RenderAssetUsages) -> Result<(FigureModel, Mesh), String> {
    let parts = Parts::open(bytes)?;
    let head = &parts.head;
    let turns = parts.floats::<4>("rest_q")?;
    let shifts = parts.floats::<3>("rest_p")?;
    let inverse = parts.floats::<12>("inverse")?;
    let above = affine(parts.floats::<12>("above")?[0]);
    let bones: Vec<Bone> = head
        .bones
        .iter()
        .enumerate()
        .map(|(i, name)| Bone {
            name: name.clone(),
            parent: usize::try_from(head.parent[i]).ok(),
            turn: Quat::from_array(turns[i]),
            shift: Vec3::from(shifts[i]),
            inverse: affine(inverse[i]),
        })
        .collect();
    if bones.len() > super::pose::MAX_BONES {
        return Err(format!("{} bones", bones.len()));
    }
    let moves = if head.clips.is_empty() {
        None
    } else {
        Some(parts.moves()?)
    };
    let model = FigureModel {
        mesh: Handle::default(),
        bones,
        above,
        tall: head.tall,
        tips: head
            .tips
            .iter()
            .map(|(bone, at)| (*bone, Vec3::from(*at)))
            .collect(),
        moves,
    };
    Ok((model, mesh(&parts, keep)?))
}

/// The surface, and around it the ink line: the same surface again, inside out, which the shader
/// pushes along normals that all corners at one place share.
fn mesh(parts: &Parts, keep: RenderAssetUsages) -> Result<Mesh, String> {
    let share = |bytes| f32::from(i16::from_le_bytes(bytes)) * parts.head.span / 32767.0;
    let mut places = group::<3, f32>(&parts.each::<2, f32>("pos", share)?);
    let mut normals: Vec<[i8; 4]> = group::<3, i8>(&parts.each::<1, i8>("nrm", i8::from_le_bytes)?)
        .into_iter()
        .map(|[x, y, z]| [x, y, z, 0])
        .collect();
    let mut index = parts.each::<2, u32>("index", |bytes| u16::from_le_bytes(bytes).into())?;
    let count = places.len();
    if normals.len() != count || index.iter().any(|corner| *corner as usize >= count) {
        return Err("mesh does not fit together".into());
    }
    let corner = |at: &[f32; 3]| at.map(f32::to_bits);
    let mut shared: HashMap<[u32; 3], Vec3> = HashMap::new();
    for (at, normal) in places.iter().zip(&normals) {
        *shared.entry(corner(at)).or_default() +=
            Vec3::new(normal[0].into(), normal[1].into(), normal[2].into());
    }
    for i in 0..count {
        let [x, y, z] = (shared[&corner(&places[i])].normalize_or_zero() * 127.0).to_array();
        normals.push([x as i8, y as i8, z as i8, 127]);
    }
    places.extend_from_within(..);
    for i in (0..index.len()).step_by(3) {
        for corner in [i + 2, i + 1, i] {
            index.push(index[corner] + count as u32);
        }
    }
    let twice = |mut values: Vec<[u8; 4]>| {
        values.extend_from_within(..);
        values
    };
    let bytes = |name: &str| Ok::<_, String>(twice(group(&parts.each::<1, u8>(name, |b| b[0])?)));
    let mut uv = group::<2, u16>(&parts.each::<2, u16>("uv", u16::from_le_bytes)?);
    uv.extend_from_within(..);
    Ok(Mesh::new(PrimitiveTopology::TriangleList, keep)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, places)
        .with_inserted_attribute(NORMAL, VertexAttributeValues::Snorm8x4(normals))
        .with_inserted_attribute(UV, VertexAttributeValues::Unorm16x2(uv))
        .with_inserted_attribute(JOINTS, VertexAttributeValues::Uint8x4(bytes("joint")?))
        .with_inserted_attribute(WEIGHTS, VertexAttributeValues::Unorm8x4(bytes("weight")?))
        .with_inserted_indices(Indices::U32(index)))
}

#[derive(Default, TypePath)]
pub struct FigureLoader;

impl AssetLoader for FigureLoader {
    type Asset = FigureModel;
    type Settings = ();
    type Error = BevyError;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _: &(),
        context: &mut LoadContext<'_>,
    ) -> Result<FigureModel, BevyError> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        let (mut model, mesh) = figure(&bytes, RenderAssetUsages::RENDER_WORLD)?;
        model.mesh = context.add_labeled_asset("mesh".to_owned(), mesh);
        Ok(model)
    }

    fn extensions(&self) -> &[&str] {
        &["fig"]
    }
}

#[derive(Default, TypePath)]
pub struct MovesLoader;

impl AssetLoader for MovesLoader {
    type Asset = Moves;
    type Settings = ();
    type Error = BevyError;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _: &(),
        _: &mut LoadContext<'_>,
    ) -> Result<Moves, BevyError> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        Ok(Parts::open(&bytes)?.moves()?)
    }

    fn extensions(&self) -> &[&str] {
        &["clips"]
    }
}

#[cfg(test)]
mod tests {
    use super::super::cast::{CAST, body};
    use super::*;

    fn read(name: &str) -> Vec<u8> {
        std::fs::read(format!(
            "{}/assets/figures/{name}",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap()
    }

    #[test]
    fn everybody_finds_the_moves_of_the_look() {
        let people = read("human.clips");
        let people = Parts::open(&people).unwrap().moves().unwrap().clips;
        for look in CAST.iter().filter(|look| body(look) == look.body) {
            let (model, _) = figure(
                &read(&format!("{}.fig", look.body)),
                RenderAssetUsages::all(),
            )
            .unwrap();
            let clips = model.moves.map_or(people.clone(), |own| own.clips);
            for name in [look.idle, look.walk, look.run, look.cast]
                .iter()
                .chain(look.strikes)
                .chain(look.falls)
            {
                assert!(
                    clips.iter().any(|clip| clip.name == *name),
                    "{} has no {name}",
                    look.name
                );
            }
        }
    }
}
