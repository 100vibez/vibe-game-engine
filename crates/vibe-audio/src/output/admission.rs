//! Share the voice limit between every kind of sound.
use super::{AudioOutput, Holder, Playing, Rank, SoundEnd};
use crate::limit::{admit, Held};
use vibe_core::ecs::Entity;
impl AudioOutput {
    /// Decides which of the sounds of `ranks` start, by the limit on voices, and fades out
    /// the sounds that give way to them. Gives for each whether it starts.
    pub(crate) fn make_room(&mut self, ranks: &[Rank]) -> Vec<bool> {
        let held_by = |holder: Holder, voice: &Playing| Held {
            entity: Some(holder),
            rank: voice.rank,
            started: voice.started,
        };
        let sources = (self.voices.iter())
            .filter(|(_, voice)| !voice.player.empty())
            .map(|(entity, voice)| held_by(Holder::Source(*entity), voice));
        let impacts = (self.impacts.iter())
            .filter(|impact| !impact.playing.player.empty())
            .map(|impact| held_by(Holder::Impact(impact.id), &impact.playing));
        let weather = self.weather.held().map(|(key, voice)| held_by(key, voice));
        let steps = (self.steps.iter())
            .filter(|step| !step.playing.player.empty())
            .map(|step| held_by(Holder::Step(step.id), &step.playing));
        let admission = admit(
            sources.chain(impacts).chain(weather).chain(steps).collect(),
            ranks,
            self.max_voices,
        );
        for holder in admission.give_way {
            match holder {
                Holder::Source(entity) => self.give_way(entity),
                Holder::Weather(key) => self.release_weather(key),
                Holder::Impact(id) => self.impact_gives_way(id),
                Holder::Step(id) => self.step_gives_way(id),
            }
        }
        admission.start
    }

    /// Fades out the sound of an entity, which gives its voice to another. A paused sound is
    /// silent and stops at once.
    fn give_way(&mut self, entity: Entity) {
        let Some(voice) = self.voices.remove(&entity) else {
            return;
        };
        self.ends.end(entity, SoundEnd::Displaced);
        if voice.controls.held() {
            voice.player.stop();
            return;
        }
        voice.controls.fade_out();
        self.fading.push((entity, voice));
    }
}
