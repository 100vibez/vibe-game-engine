//! The light that the parts of all entities send back. A reflection probe is drawn again when it
//! changes.

use glam::Vec3;
use vibe_core::ecs::Entity;

use super::{DrawObject, SurfaceKind};
use crate::gi::TraceObject;
use crate::material::TextureFlags;
use crate::pbr::ModelUniformPbr;

/// The light of every part of the table, by entity and by the number of the part.
#[derive(Default)]
pub(super) struct PartLights {
    parts: Vec<PartLight>,
}

/// The light of a part of an entity, which has a row of its own in the table.
struct PartLight {
    entity: Entity,
    /// Which of the rows of its entity it is, in the order of the table.
    number: u32,
    /// What its row says, at every level of detail: a probe chooses its levels by itself. `None`
    /// for what is only blended, which no probe shows.
    row: Option<[f32; 8]>,
    /// The mean colour and glow with its pictures, which can arrive after the part. Only the parts
    /// that bounced light meets have it.
    mean: Option<[Vec3; 2]>,
}

impl PartLights {
    /// Takes the contents of a new table. Returns whether a part reflects, sends out or passes
    /// other light than before.
    ///
    /// Only the same part of the same entity is compared, as the order of the entities changes
    /// with their components. What appears or disappears is found by its place.
    pub fn replace(
        &mut self,
        objects: &[DrawObject],
        rows: &[ModelUniformPbr],
        traced: &[TraceObject],
    ) -> bool {
        let mut owners = vec![None; rows.len()];
        for object in objects {
            let owner = owners[object.row as usize].get_or_insert((object.entity, false));
            owner.1 |= object.kind != SurfaceKind::Transparent;
        }
        let mut means = vec![None; rows.len()];
        for object in traced {
            means[object.row as usize] = Some([object.albedo, object.emissive]);
        }
        let of_row = |(index, owner): (usize, Option<(Entity, bool)>)| {
            let (entity, is_shown) = owner?;
            Some(PartLight {
                entity,
                number: 0,
                row: is_shown.then(|| light_of(&rows[index])),
                mean: means[index],
            })
        };
        let mut parts: Vec<_> = owners.into_iter().enumerate().filter_map(of_row).collect();
        // Keeps the order of the rows of an entity.
        parts.sort_by_key(|part| part.entity);
        for index in 1..parts.len() {
            if parts[index].entity == parts[index - 1].entity {
                parts[index].number = parts[index - 1].number + 1;
            }
        }
        let before = std::mem::replace(&mut self.parts, parts);
        self.differ_from(&before)
    }

    /// Both sides are in the order of their entities and numbers.
    fn differ_from(&self, before: &[PartLight]) -> bool {
        let mut before = before.iter().peekable();
        self.parts.iter().any(|new| {
            while before.next_if(|old| old.key() < new.key()).is_some() {}
            let same = before.next_if(|old| old.key() == new.key());
            same.is_some_and(|old| old.is_other_than(new))
        })
    }
}

impl PartLight {
    fn key(&self) -> (Entity, u32) {
        (self.entity, self.number)
    }

    fn is_other_than(&self, new: &Self) -> bool {
        let means = self.mean.zip(new.mean);
        self.row != new.row || means.is_some_and(|(old, new)| old != new)
    }
}

/// The colour of a row, its glow or the light that it passes, the strength of the glow, and whether
/// the colour ends at white.
fn light_of(row: &ModelUniformPbr) -> [f32; 8] {
    let [red, green, blue, _] = row.base_color;
    let [glow_red, glow_green, glow_blue, _] = row.emissive_color;
    let ends = row.texture_params[0] as u32 & TextureFlags::ENDS_AT_WHITE;
    [
        red,
        green,
        blue,
        glow_red,
        glow_green,
        glow_blue,
        row.metallic_roughness[2],
        ends as f32,
    ]
}
