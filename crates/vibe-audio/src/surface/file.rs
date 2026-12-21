//! Reading a `.vsurface` file so that an error in its `[steps]` table names its own line.
//!
//! A table tagged by its `model` is read whole before the model chooses its fields, which
//! loses the place of each field. So the file is read twice: first for the model alone, then
//! with the table read straight into the fields of that model, without its `model`.

use std::fmt;
use std::marker::PhantomData;

use serde::de::{
    value::MapAccessDeserializer, DeserializeOwned, DeserializeSeed, Deserializer, IgnoredAny,
    IntoDeserializer, MapAccess, Visitor,
};
use serde::Deserialize;
use vibe_assets::{read_toml, TomlError};

use super::SurfaceSounds;
use crate::synth::{GrainSteps, StepsDescription};
use crate::{ImpactDescription, ModeShape};

/// The model that a `[steps]` table names, read alone.
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Model {
    Grains,
    Grass,
    Board,
}

/// The first reading: the model of the steps, if the file has steps. Other fields are left
/// to the second reading.
#[derive(Deserialize)]
struct Models {
    steps: Option<ModelOnly>,
    impact: Option<ImpactModel>,
}

#[derive(Deserialize)]
struct ImpactModel {
    #[serde(default)]
    modes: ModeShape,
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct WaterFields {
    modes: ModeShape,
    size: f32,
    volume: f32,
}

impl Default for WaterFields {
    fn default() -> Self {
        Self {
            modes: ModeShape::Water,
            size: 0.4,
            volume: 1.0,
        }
    }
}

impl From<WaterFields> for ImpactDescription {
    fn from(water: WaterFields) -> Self {
        Self {
            modes: water.modes,
            size: water.size,
            volume: water.volume,
            ..Self::default()
        }
    }
}

#[derive(Deserialize)]
struct ModelOnly {
    model: Model,
}

/// The second reading, with the fields of the model `T`.
#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
#[serde(bound = "T: DeserializeOwned, I: DeserializeOwned")]
struct File<T, I> {
    impact: Option<I>,
    steps: Option<WithoutModel<T>>,
}

impl<T, I> Default for File<T, I> {
    fn default() -> Self {
        Self {
            impact: None,
            steps: None,
        }
    }
}

/// The surface that `text` describes, each error at its own line.
pub(super) fn read(text: &str) -> Result<SurfaceSounds, TomlError> {
    let Models { steps, impact } = read_toml(text)?;
    if impact.is_some_and(|impact| impact.modes == ModeShape::Water) {
        read_surface::<WaterFields>(text, steps)
    } else {
        read_surface::<ImpactDescription>(text, steps)
    }
}

fn read_surface<I: DeserializeOwned + Into<ImpactDescription>>(
    text: &str,
    steps: Option<ModelOnly>,
) -> Result<SurfaceSounds, TomlError> {
    let Some(ModelOnly { model }) = steps else {
        let File::<GrainSteps, I> { impact, .. } = read_toml(text)?;
        return Ok(SurfaceSounds {
            impact: impact.map(Into::into),
            steps: None,
        });
    };
    let (impact, steps) = match model {
        Model::Grains => read_with::<_, I>(text, StepsDescription::Grains)?,
        Model::Grass => read_with::<_, I>(text, StepsDescription::Grass)?,
        Model::Board => read_with::<_, I>(text, StepsDescription::Board)?,
    };
    Ok(SurfaceSounds { impact, steps })
}

type Read = (Option<ImpactDescription>, Option<StepsDescription>);

fn read_with<T: DeserializeOwned, I: DeserializeOwned + Into<ImpactDescription>>(
    text: &str,
    described: fn(T) -> StepsDescription,
) -> Result<Read, TomlError> {
    let file: File<T, I> = read_toml(text)?;
    Ok((
        file.impact.map(Into::into),
        file.steps.map(|steps| described(steps.0)),
    ))
}

/// The fields of a model, from a table that also names the model.
struct WithoutModel<T>(T);

impl<'de, T: DeserializeOwned> Deserialize<'de> for WithoutModel<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(Fields(PhantomData))
    }
}

struct Fields<T>(PhantomData<T>);

impl<'de, T: DeserializeOwned> Visitor<'de> for Fields<T> {
    type Value = WithoutModel<T>;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a table of steps")
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
        T::deserialize(MapAccessDeserializer::new(SkipModel(map))).map(WithoutModel)
    }
}

/// The fields of a table without its `model`. The keys and values are still read by the
/// reader of the file, which gives each error its place.
struct SkipModel<A>(A);

impl<'de, A: MapAccess<'de>> MapAccess<'de> for SkipModel<A> {
    type Error = A::Error;

    fn next_key_seed<K: DeserializeSeed<'de>>(
        &mut self,
        seed: K,
    ) -> Result<Option<K::Value>, A::Error> {
        let mut seed = Some(seed);
        while let Some(key) = self.0.next_key_seed(KeySeed(&mut seed))? {
            match key {
                Some(key) => return Ok(Some(key)),
                None => {
                    self.0.next_value::<IgnoredAny>()?;
                }
            }
        }
        Ok(None)
    }

    fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, A::Error> {
        self.0.next_value_seed(seed)
    }
}

/// A key of the table: `None` for `model`, else the key as the fields read it.
struct KeySeed<'a, K>(&'a mut Option<K>);

impl<'de, K: DeserializeSeed<'de>> DeserializeSeed<'de> for KeySeed<'_, K> {
    type Value = Option<K::Value>;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        deserializer.deserialize_str(self)
    }
}

impl<'de, K: DeserializeSeed<'de>> Visitor<'de> for KeySeed<'_, K> {
    type Value = Option<K::Value>;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("the name of a field")
    }

    fn visit_str<E: serde::de::Error>(self, key: &str) -> Result<Self::Value, E> {
        if key == "model" {
            return Ok(None);
        }
        let seed = self.0.take().expect("one key is read at a time");
        seed.deserialize(key.into_deserializer()).map(Some)
    }
}
