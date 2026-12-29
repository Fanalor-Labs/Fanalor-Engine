//! What the engine holds to make a sound.

mod bus_volumes;
mod effects;
mod feeding;
mod voices;

use std::fmt;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

use crate::bus::{BusId, Buses, MAX_BUSES};
use crate::clip::Clip;
use crate::command::Command;
use crate::device::Output;
use crate::effect::EffectDesc;
use crate::retired::Retired;
use crate::stream::Streamer;
use crate::voice::VoiceId;

/// The game's end of the audio thread.
///
/// One per app. Every method is a message posted to the mixer and returns
/// immediately; nothing here blocks or touches a sample. The two that do real
/// work do it here so the audio thread does not: a streamed clip's decoder is
/// opened and primed by [`play`](Self::play), and a bus's effects are built,
/// delay lines and all, by [`set_bus_effects`](Self::set_bus_effects).
///
/// **A silent `Audio` is a working `Audio`.** When there is no output device —
/// a CI runner, a machine with the sound card disabled, a laptop with
/// everything unplugged — [`open`](Self::open) logs once and hands back one of
/// these that accepts every call and issues real [`VoiceId`]s. That is the
/// same rule the rest of the engine already follows: a missing texture draws a
/// checker, a missing camera keeps the default framing, and neither stops the
/// app. It is also what makes the layer above testable, because
/// [`Audio::default`] is the silent one.
pub struct Audio {
    /// `None` once there is no thread to talk to: no device at startup, or a
    /// stream that has gone away since.
    commands: Option<Sender<Command>>,
    /// Clips and feeds coming back from finished voices, to be dropped on
    /// this thread.
    retired: Option<Receiver<Retired>>,
    /// The live stream. Never read — dropping it is what stops the sound.
    output: Option<Output>,
    /// The next id to hand out. See [`VoiceId`] on why it never wraps.
    next: u64,
    /// The bus names, which only this thread ever reads.
    buses: Buses,
    /// The volume each bus was last told to head for, by [`BusId::index`].
    ///
    /// The main thread's copy of what the mixer holds, kept for two readers:
    /// a settings screen showing its sliders, and [`connect`](Self::connect)
    /// handing a new device the mix the game already set on a silent one.
    bus_volumes: [f32; MAX_BUSES],
    /// Decodes every streamed clip that is playing, off the audio thread.
    streamer: Streamer,
    /// The track [`play_music`](Self::play_music) last started, and its
    /// voice: what the next one cross-fades from.
    music: Option<(VoiceId, Clip)>,
    /// Each bus's effects as last described, by [`BusId::index`]: the main
    /// thread's copy, for a settings screen and for a device opened late.
    bus_effects: Vec<Vec<EffectDesc>>,
    /// The buses the last [`apply_layout`](Self::apply_layout) set, so the
    /// next one can put back any it no longer lists.
    layout: Vec<BusId>,
}

impl Audio {
    /// Opens the default output device, or falls back to silence.
    ///
    /// Never fails, for the reason on the type. The failure is logged once,
    /// here, rather than at every call that would have made a sound.
    pub fn open() -> Self {
        let mut audio = Self::silent();
        audio.connect();
        audio
    }

    /// An `Audio` with no device behind it, which accepts everything and plays
    /// nothing.
    pub fn silent() -> Self {
        Self {
            commands: None,
            retired: None,
            output: None,
            next: 1,
            buses: Buses::default(),
            bus_volumes: [1.0; MAX_BUSES],
            streamer: Streamer::new(),
            music: None,
            bus_effects: vec![Vec::new(); MAX_BUSES],
            layout: Vec::new(),
        }
    }

    /// The same `Audio` with `buses` as its table instead of
    /// [`Buses::default`], every one at unity and with no effects.
    pub fn with_buses(mut self, buses: Buses) -> Self {
        self.buses = buses;
        self.bus_volumes = [1.0; MAX_BUSES];
        for index in 0..MAX_BUSES {
            if !self.bus_effects[index].is_empty() {
                self.set_bus_effects(BusId::from_index(index), Vec::new());
            }
        }
        self.layout.clear();
        for index in 0..MAX_BUSES {
            self.send(Command::SetBusVolume {
                bus: BusId::from_index(index),
                volume: 1.0,
                over: Duration::ZERO,
            });
        }
        self
    }

    /// Opens the default output device under this `Audio`, keeping its buses,
    /// their volumes and its ids.
    ///
    /// What lets a game configure the mix before there is a window: the app
    /// holds a silent `Audio` until the device can be opened, and the volumes
    /// set on it are handed to the new mixer here rather than lost. A no-op
    /// if a device is already open; logs once and stays silent if none can be.
    pub fn connect(&mut self) {
        if self.commands.is_some() {
            return;
        }

        let (sender, receiver) = channel();
        let (retire_sender, retire_receiver) = channel();

        match Output::open(receiver, retire_sender) {
            Ok(output) => {
                self.commands = Some(sender);
                self.retired = Some(retire_receiver);
                self.output = Some(output);
                self.replay_bus_volumes();
                self.replay_bus_effects();
            }
            Err(e) => log::warn!("{e}; the game will run without sound"),
        }
    }

    /// Sends the mixer every bus volume that is not unity, which is all a new
    /// mixer needs told.
    fn replay_bus_volumes(&mut self) {
        let volumes = self.bus_volumes;
        for (index, volume) in volumes.into_iter().enumerate() {
            if volume != 1.0 {
                self.send(Command::SetBusVolume {
                    bus: BusId::from_index(index),
                    volume,
                    over: Duration::ZERO,
                });
            }
        }
    }

    /// Starts output the platform held back until the user interacted — a
    /// browser does, until a key, a click or a touch's lift activates the
    /// page; asked outside one, it is refused quietly. A no-op without a
    /// device, and natively, where the stream is already playing.
    pub fn resume(&self) {
        if let Some(output) = &self.output {
            output.resume();
        }
    }

    /// Goes on playing on the device that is the default now, when the one
    /// it played on went away: headphones put on or taken off a phone. To be
    /// asked once in a while: nothing while the device is there.
    pub fn follow_device(&mut self) {
        let Some(output) = self.output.as_mut().filter(|o| o.is_gone()) else {
            return;
        };
        match output.reopen() {
            Ok(()) => log::info!("the audio device changed; playing on the new one"),
            Err(e) => log::debug!("no audio device to go on with yet: {e}"),
        }
    }

    /// Holds output where it is until [`resume`](Self::resume): an app that
    /// has left a phone's screen is not heard, and its sounds go on from
    /// where they were when it returns. A no-op without a device.
    pub fn pause(&self) {
        if let Some(output) = &self.output {
            output.pause();
        }
    }

    /// Whether the device is playing: `false` while a browser holds it back
    /// for a user gesture ([`resume`](Self::resume)), and with no device.
    pub fn is_running(&self) -> bool {
        self.output.as_ref().is_some_and(Output::is_running)
    }

    /// Whether anything can actually be heard.
    pub fn is_silent(&self) -> bool {
        self.commands.is_none()
    }

    /// Samples per second per channel the device runs at, if there is one.
    pub fn rate(&self) -> Option<u32> {
        self.output.as_ref().map(Output::rate)
    }

    /// Samples per frame the device expects, if there is one.
    pub fn channels(&self) -> Option<u16> {
        self.output.as_ref().map(Output::channels)
    }

    /// Frees what finished voices handed back, and decodes the streams that
    /// are decoded on this thread.
    ///
    /// Called once a frame by the loop, next to the other end-of-frame work.
    /// Doing it here rather than in the callback is the whole point of the
    /// retirement channel: this is the thread that can afford to free a
    /// megabyte of samples. The streams decoded here are every stream on the
    /// web, which has no thread to give them, and none natively — see
    /// [`Streamer`].
    pub fn end_frame(&mut self) {
        self.streamer.pump();
        let Some(retired) = self.retired.as_ref() else {
            return;
        };
        // Each `recv` moves a voice's leftovers into this scope, where they
        // are dropped.
        for leftovers in retired.try_iter() {
            drop(leftovers);
        }
    }

    /// Posts a message, going silent if the audio thread has gone away.
    ///
    /// A closed channel means the stream was torn down — an unplugged device
    /// on some hosts. Dropping the sender turns this into the silent `Audio`
    /// the type documents, so the next thousand sounds cost nothing and log
    /// nothing rather than failing one at a time.
    fn send(&mut self, command: Command) {
        let Some(sender) = self.commands.as_ref() else {
            return;
        };
        if sender.send(command).is_err() {
            log::warn!("the audio device stopped; the game will run without sound");
            self.commands = None;
            self.retired = None;
            self.output = None;
            self.music = None;
        }
    }
}

/// Silent, so `App::default()` and every test that builds one need no device.
impl Default for Audio {
    fn default() -> Self {
        Self::silent()
    }
}

impl fmt::Debug for Audio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Audio")
            .field("silent", &self.is_silent())
            .field("rate", &self.rate())
            .field("channels", &self.channels())
            .finish()
    }
}

#[cfg(test)]
mod tests;
