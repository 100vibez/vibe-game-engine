//! The opening of the sound output: the default device with the buffer of the settings, or a
//! mixer that the program reads.

use std::num::NonZero;
use std::sync::Mutex;

use rodio::cpal::BufferSize;
use rodio::mixer::{Mixer, MixerSource};
use rodio::{DeviceSinkBuilder, DeviceSinkError, MixerDeviceSink, SampleRate};

use super::{DeviceBuffer, OutputStatus};
use crate::voice::STEREO;

/// The mixer of an open output.
pub(crate) enum Mixing {
    /// The device reads the mixer. Closing the device stops it, so it is kept.
    Device(MixerDeviceSink),
    /// The program reads the mixer at a rate.
    Offline(Mixer, Mutex<MixerSource>, SampleRate),
}

impl Mixing {
    pub(crate) fn mixer(&self) -> &Mixer {
        match self {
            Self::Device(device) => device.mixer(),
            Self::Offline(mixer, ..) => mixer,
        }
    }

    /// The samples per second of the mix.
    pub(crate) fn rate(&self) -> SampleRate {
        match self {
            Self::Device(device) => device.config().sample_rate(),
            Self::Offline(.., rate) => *rate,
        }
    }
}

/// The buffer size that the device is asked for. A buffer of no frames is the size that the
/// system chooses.
pub(super) fn buffer_size(buffer: DeviceBuffer) -> BufferSize {
    match buffer {
        DeviceBuffer::Frames(frames) if frames > 0 => BufferSize::Fixed(frames),
        _ => BufferSize::Default,
    }
}

/// Opens the default sound device with a buffer of `size`.
pub(super) fn open_device(size: BufferSize) -> (OutputStatus, Result<Mixing, String>) {
    match open_sink(size) {
        Ok(mut device) => {
            device.log_on_drop(false);
            (OutputStatus::Device, Ok(Mixing::Device(device)))
        }
        Err(err) => (OutputStatus::None, Err(format!("no sound device: {err}"))),
    }
}

/// Opens the default device with a buffer of `size`. When the device does not take the size,
/// the log says so and the device gets the size that the system chooses. When that fails too,
/// or there is no default device, the library tries its own size and the other devices.
fn open_sink(size: BufferSize) -> Result<MixerDeviceSink, DeviceSinkError> {
    let Ok(builder) = DeviceSinkBuilder::from_default_device() else {
        return DeviceSinkBuilder::open_default_sink();
    };
    let err = match builder.with_buffer_size(size).open_stream() {
        Ok(sink) => return Ok(sink),
        Err(err) => err,
    };
    if let BufferSize::Fixed(frames) = size {
        log::warn!(
            "The sound device does not take a buffer of {frames} frames ({err}); \
             it gets the size that the system chooses"
        );
        let system = DeviceSinkBuilder::from_default_device()
            .and_then(|builder| builder.with_buffer_size(BufferSize::Default).open_stream());
        if system.is_ok() {
            return system;
        }
    }
    DeviceSinkBuilder::open_default_sink()
}

/// A stereo mixer that the program reads.
pub(super) fn offline(sample_rate: u32) -> (OutputStatus, Result<Mixing, String>) {
    let Some(rate) = NonZero::new(sample_rate) else {
        return (OutputStatus::None, Err("the sample rate is 0".into()));
    };
    let (mixer, source) = rodio::mixer::mixer(STEREO, rate);
    (
        OutputStatus::Offline,
        Ok(Mixing::Offline(mixer, Mutex::new(source), rate)),
    )
}
