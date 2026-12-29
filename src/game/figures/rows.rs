//! What the shaders need to know about everybody: in row 0 the light of the stage, in every other
//! row a figure's state and bones. Shaders find a figure's row by its mesh tag.
use super::pose::MAX_BONES;
use crate::game::sheet::{Carrier, Sheet, carry};
use bevy::{math::Affine3A, prelude::*};

const WIDTH: usize = STATE + MAX_BONES * 3;
const ROWS: usize = 384;
/// Texels of a row before the bones.
pub const STATE: usize = 8;

#[derive(Resource)]
pub struct Rows {
    sheet: Sheet,
    /// Rows that belong to somebody.
    taken: Vec<bool>,
}

impl FromWorld for Rows {
    fn from_world(world: &mut World) -> Self {
        let mut taken = vec![false; ROWS];
        taken[0] = true;
        let mut sheet = Sheet::new(world, WIDTH, ROWS);
        sheet.filled = 1;
        Self { sheet, taken }
    }
}

impl Carrier for Rows {
    fn sheet(&self) -> &Sheet {
        &self.sheet
    }
}

impl Rows {
    pub fn image(&self) -> Handle<Image> {
        self.sheet.image.clone()
    }

    pub fn take(&mut self) -> Option<u32> {
        let row = self.taken.iter().position(|taken| !taken)?;
        self.taken[row] = true;
        self.sheet.filled = self.sheet.filled.max(row + 1);
        Some(row as u32)
    }

    pub fn give_back(&mut self, row: u32) {
        self.taken[row as usize] = false;
        self.sheet.filled = self.taken.iter().rposition(|taken| *taken).unwrap_or(0) + 1;
    }

    pub fn row(&mut self, row: u32) -> &mut [Vec4] {
        self.sheet.row(row as usize)
    }

    pub fn set_bones(&mut self, row: u32, bones: &[Affine3A]) {
        let rows = self.row(row)[STATE..].as_chunks_mut::<3>().0;
        for (texels, bone) in rows.iter_mut().zip(bones) {
            let (m, t) = (bone.matrix3, bone.translation);
            for (i, texel) in texels.iter_mut().enumerate() {
                *texel = Vec4::new(m.x_axis[i], m.y_axis[i], m.z_axis[i], t[i]);
            }
        }
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Rows>();
    carry::<Rows>(app);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_rows_in_use_are_sent() {
        let mut world = World::new();
        world.init_resource::<Assets<Image>>();
        let mut rows = Rows::from_world(&mut world);
        let taken: Vec<_> = (0..3).map(|_| rows.take().unwrap()).collect();
        assert_eq!((taken, rows.sheet.filled), (vec![1, 2, 3], 4));
        rows.give_back(3);
        rows.give_back(1);
        assert_eq!(rows.sheet.filled, 3);
        assert_eq!(rows.take(), Some(1));
    }
}
