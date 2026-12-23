//! Use the authored lamp references while the lid is clear of the bowl.
use vibe_engine::prelude::*;

/// Keep perceived luminance at the authored colour of the player lamp.
pub(super) const INTENSITY_SCALE: f32 = 0.887;

const SEATED: f32 = 0.125;

pub(super) struct BowlShadows {
    roots: Vec<Entity>,
    reference: vibe_engine::scene::EntityRef,
    excluded: bool,
}

impl BowlShadows {
    pub(super) fn from_scene(world: &mut World, scene: &super::Scene) -> Self {
        let lamp = scene.names["Sunlight"];
        let water = scene.names["Still water"];
        let id = world
            .resource::<vibe_engine::scene::EntityIdMap>()
            .get_id(lamp)
            .expect("scene lamp");
        let roots = world
            .query::<(Entity, &ExcludeFromLampShadow)>()
            .iter(world)
            .filter(|(root, mark)| *root != water && mark.lamp.is_some_and(|r| r.entity() == lamp))
            .map(|(root, _)| root)
            .collect();
        Self {
            roots,
            reference: vibe_engine::scene::EntityRef::new(id, lamp),
            excluded: true,
        }
    }

    pub(super) fn update(&mut self, world: &mut World, travel: f32) {
        let exclude = travel > SEATED;
        if self.excluded == exclude {
            return;
        }
        self.excluded = exclude;
        for &root in &self.roots {
            if exclude {
                world.insert(
                    root,
                    ExcludeFromLampShadow {
                        lamp: Some(self.reference),
                    },
                );
            } else {
                world.remove::<ExcludeFromLampShadow>(root);
            }
        }
    }
}

/// At the caster change the lamp contributes zero on both sides. Ease out of the
/// ember and into the open emitter so a shadow cannot pop on a still-bright bank.
pub(super) fn output(travel: f32, ember: f32, open: f32) -> f32 {
    let smooth = |t: f32| {
        let t = t.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    if travel <= SEATED {
        ember * smooth(1.0 - travel / SEATED)
    } else {
        open * smooth((travel - SEATED) / SEATED)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn changing_the_caster_set_contributes_no_light_from_either_side() {
        for t in [SEATED - 0.0001, SEATED, SEATED + 0.0001] {
            assert!(output(t, 3.5, 50.0) < 0.0001);
        }
        assert_eq!(output(0.0, 3.5, 50.0), 3.5);
        assert_eq!(output(0.5, 3.5, 50.0), 50.0);
    }
}
