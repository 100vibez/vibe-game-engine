//! The chamber has a quiet bed. Mechanical cues belong to the object that made them.
use super::{Play, Scene};
use vibe_engine::audio::{AudioSource, DripSound, StreamSound, WindSound};
use vibe_engine::prelude::*;

#[derive(Default)]
pub(super) struct Sounds {
    open: bool,
    lifted: bool,
    seated: bool,
    aperture: f32,
    support: bool,
    answering: bool,
}

impl Sounds {
    pub(super) fn start(world: &mut World, scene: &Scene) -> Self {
        let drip = Transform::from_position(scene.wake + Vec3::new(-2.2, 1.1, 2.0));
        world.spawn((
            drip,
            GlobalTransform::from(drip),
            DripSound {
                drops_per_second: 0.35,
            },
        ));
        let water = Transform::from_position(scene.receiver.origin - Vec3::Y * 11.0);
        world.spawn((
            water,
            GlobalTransform::from(water),
            StreamSound { flow: 0.21 },
        ));
        world.spawn(WindSound {
            speed: 6.0,
            gustiness: 0.12,
            priority: -2,
        });
        Self {
            seated: true,
            ..Default::default()
        }
    }
}

fn source<'a>(
    world: &'a mut World,
    scene: &Scene,
    name: &str,
) -> Option<vibe_engine::ecs::Mut<'a, AudioSource>> {
    world.get_mut::<AudioSource>(*scene.names.get(name)?)
}

fn cue(world: &mut World, scene: &Scene, name: &str) {
    if let Some(mut emitter) = source(world, scene, name) {
        emitter.play();
    }
}

fn stop(world: &mut World, scene: &Scene, name: &str) {
    if let Some(mut emitter) = source(world, scene, name) {
        emitter.stop();
    }
}

impl Play {
    fn sound_lid(&self, world: &mut World, open: bool, aperture: f32) {
        if open != self.sounds.open {
            cue(
                world,
                &self.scene,
                if open { "Clasp click" } else { "Lid closes" },
            );
        }
        if !open && self.sounds.open {
            stop(world, &self.scene, "Sun tone");
            stop(world, &self.scene, "Hinge");
        }
        if open && self.sounds.aperture < 0.025 && aperture >= 0.025 {
            cue(world, &self.scene, "Hinge");
        }
        if open && self.sounds.aperture < 0.12 && aperture >= 0.12 {
            cue(world, &self.scene, "Sun tone");
        }
    }

    pub(super) fn sound(&mut self, world: &mut World) {
        let open = self.bowl.is_open();
        let aperture = self.bowl.aperture();
        self.sound_lid(world, open, aperture);
        let lifted = !self.bowl.resting();
        let seated = !lifted && !self.bowl.in_transfer();
        if lifted && !self.sounds.lifted {
            cue(world, &self.scene, "Bowl lifted");
        }
        if seated && !self.sounds.seated {
            cue(world, &self.scene, "Bowl seated");
        }
        let support = !self.shadow.is_patch() && self.shadow.surfaces().next().is_some();
        if support && !self.sounds.support {
            cue(world, &self.scene, "Shadow catches");
        }
        let answering = self.great_bowl.answering();
        if answering && !self.sounds.answering {
            for name in ["Great bowl answers", "Second partial", "Third partial"] {
                cue(world, &self.scene, name);
            }
        }
        self.sounds = Sounds {
            open,
            lifted,
            seated,
            aperture,
            support,
            answering,
        };
    }
}
