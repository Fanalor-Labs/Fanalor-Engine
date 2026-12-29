//! The output device, and the callback that feeds it.
//!
//! The whole of this crate's contact with the operating system, and
//! deliberately the thinnest part of it: the device is asked for a buffer
//! shape, and everything that decides what goes in the buffer is
//! [`Mixer`](crate::Mixer), which has no device and is therefore testable on a
//! machine with no sound card. There are no unit tests below for that reason —
//! what could be tested here is `cpal`, and what is ours is tested next door.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, StreamConfig};

use crate::command::Command;
use crate::error::AudioError;
use crate::mixer::Mixer;
use crate::retired::Retired;

/// A running output stream and the shape it runs at.
///
/// Dropping it stops the sound: `cpal` closes the stream with the handle, so
/// this is kept alive for exactly as long as audio should be audible.
pub struct Output {
    /// Dropped at the right time — see above — and otherwise only started
    /// again ([`Output::resume`]); every message for the mixer goes down the
    /// command channel instead.
    stream: cpal::Stream,
    rate: u32,
    channels: u16,
    /// The mixer, for the next stream when this one's device goes away.
    feed: Arc<Mutex<Feed>>,
    /// Said by the stream: its device went away, and it with it.
    gone: Arc<AtomicBool>,
}

/// What fills the buffers: the mixer, and what the game tells it.
struct Feed {
    mixer: Mixer,
    commands: Receiver<Command>,
}

impl Output {
    /// Opens the default output device and starts feeding it from `commands`.
    ///
    /// Finished clips are sent back through `retired` so their memory is freed
    /// on the thread that asked for them rather than inside the callback.
    pub fn open(commands: Receiver<Command>, retired: Sender<Retired>) -> Result<Self, AudioError> {
        let host = cpal::default_host();
        let device = host.default_output_device().ok_or(AudioError::NoDevice)?;
        let supported = float_config(&device)?;

        let rate = supported.sample_rate();
        let channels = supported.channels();
        let config = StreamConfig {
            channels,
            sample_rate: rate,
            // Let the host pick. A fixed size is a latency choice, and this
            // engine has nothing yet that would justify making one — a wrong
            // guess is either an underrun or a delay on every sound.
            buffer_size: cpal::BufferSize::Default,
        };

        let mixer = Mixer::new(rate, channels).retiring_to(retired);
        let feed = Arc::new(Mutex::new(Feed { mixer, commands }));
        let gone = Arc::new(AtomicBool::new(false));
        let stream = start(&device, config, &feed, &gone)?;

        log::info!("audio: {channels} channels at {rate} Hz");

        Ok(Self {
            stream,
            rate,
            channels,
            feed,
            gone,
        })
    }

    /// Whether the stream's device went away and took it along: a phone's
    /// does as headphones are put on or taken off.
    pub fn is_gone(&self) -> bool {
        self.gone.load(Ordering::Relaxed)
    }

    /// Goes on, from the same sample, on the device that is the default
    /// now, at the rate and channels the mixer already runs at.
    pub fn reopen(&mut self) -> Result<(), AudioError> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or(AudioError::NoDevice)?;
        let config = StreamConfig {
            channels: self.channels,
            sample_rate: self.rate,
            buffer_size: cpal::BufferSize::Default,
        };
        let gone = Arc::new(AtomicBool::new(false));
        self.stream = start(&device, config, &self.feed, &gone)?;
        self.gone = gone;
        Ok(())
    }

    /// Starts the stream again, if something held it back.
    ///
    /// A browser keeps a page's audio suspended until the user interacts with
    /// it — the `play` in [`Output::open`] runs too early there and is
    /// refused quietly — so the loop calls this from keys, clicks and
    /// touches until [`is_running`](Self::is_running). Natively the stream
    /// is already playing and this changes nothing.
    pub fn resume(&self) {
        if let Err(e) = self.stream.play() {
            log::warn!("audio output could not start: {e}");
        }
    }

    /// Stops the stream where it is until [`resume`](Self::resume).
    pub fn pause(&self) {
        if let Err(e) = self.stream.pause() {
            log::warn!("audio output could not be paused: {e}");
        }
    }

    /// Whether the stream is playing — natively from the start; in a
    /// browser once the page's `AudioContext` reports `running`, which it
    /// does only after a [`resume`](Self::resume) asked inside an event the
    /// browser lets start sound, and a beat later (its promise settles
    /// after the event). Built with wasm atomics the context is another
    /// thread's, so this reads `false` there, and a caller keeps asking.
    pub fn is_running(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        {
            true
        }
        #[cfg(all(target_arch = "wasm32", not(target_feature = "atomics")))]
        {
            // The WebAudio host's stream behind cpal's platform enum (its
            // only variant without atomics), which hands out its context.
            #[allow(unreachable_patterns)]
            match self.stream.as_inner() {
                cpal::platform::StreamInner::WebAudio(stream) => {
                    stream.audio_context().state() == web_sys::AudioContextState::Running
                }
                _ => false,
            }
        }
        #[cfg(all(target_arch = "wasm32", target_feature = "atomics"))]
        {
            false
        }
    }

    /// Samples per second per channel the device runs at.
    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// Samples per frame the device expects.
    pub fn channels(&self) -> u16 {
        self.channels
    }
}

/// Opens a stream of `device`'s that plays what `feed` mixes, and says in
/// `gone` when the device went away.
fn start(
    device: &cpal::Device,
    config: StreamConfig,
    feed: &Arc<Mutex<Feed>>,
    gone: &Arc<AtomicBool>,
) -> Result<cpal::Stream, AudioError> {
    let (feed, gone) = (Arc::clone(feed), Arc::clone(gone));
    let stream = device
        .build_output_stream(
            config,
            move |out: &mut [f32], _| {
                // One stream at a time holds it, so it is never waited for;
                // the last buffer of one going away is silence.
                let Ok(mut feed) = feed.try_lock() else {
                    out.fill(0.0);
                    return;
                };
                let Feed { mixer, commands } = &mut *feed;
                // Everything the game said since the last buffer, applied
                // before a sample is written: a sound triggered this frame
                // starts in this buffer rather than the next.
                //
                // `try_iter` never blocks. A callback that waited on the
                // game would miss its deadline and the speakers would get
                // a gap — the one thing an audio thread must never do.
                for command in commands.try_iter() {
                    mixer.apply(command);
                }
                mixer.render(out);
            },
            // Not fatal: `cpal` reports a device that was unplugged or a
            // buffer that arrived late. The first is `Output::reopen`'s to
            // mend where the platform does not; the second passes.
            move |e| {
                log::error!("audio stream error: {e}");
                if e.kind() == cpal::ErrorKind::DeviceNotAvailable {
                    gone.store(true, Ordering::Relaxed);
                }
            },
            None,
        )
        .map_err(|source| AudioError::Device(Box::new(source)))?;

    // Required on every backend since `cpal` 0.18 — before it, some
    // started on their own and some did not.
    stream
        .play()
        .map_err(|source| AudioError::Device(Box::new(source)))?;
    Ok(stream)
}

/// The device's own configuration if it is already 32-bit float, else the
/// first float configuration it offers.
///
/// Everything downstream of here is `f32`, so a device that cannot take
/// floats is refused rather than converted: the conversion would be one more
/// buffer and one more format to test, and no host this engine targets is
/// without a float path — WASAPI, CoreAudio and PulseAudio all take floats
/// natively, and ALSA's `plug` layer converts before the hardware.
fn float_config(device: &cpal::Device) -> Result<cpal::SupportedStreamConfig, AudioError> {
    if let Ok(config) = device.default_output_config() {
        if config.sample_format() == SampleFormat::F32 {
            return Ok(config);
        }
    }

    device
        .supported_output_configs()
        .map_err(|source| AudioError::Device(Box::new(source)))?
        .filter(|range| range.sample_format() == SampleFormat::F32)
        .find_map(|range| range.try_with_standard_sample_rate())
        .ok_or(AudioError::NoFloatConfig)
}
