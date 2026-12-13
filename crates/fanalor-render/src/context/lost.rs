//! A lost device: recorded when it happens, read by whoever draws next.
//!
//! The engine never destroys its device, but a driver reset, an unplugged
//! GPU or a browser that cannot share its canvas (Chromium's ANGLE GL path)
//! can. Every GPU call after that fails on its own terms, far from the
//! cause, so the loss is recorded once, here, from the device's lost
//! callback, and the frame's caller asks [`GpuContext::is_lost`] before
//! drawing. Making a device again is the platform's (`fanalor-core`,
//! decision d158): this crate offers the fallible constructors
//! ([`GpuContext::try_new`]) and [`GpuContext::release_surface`].
//!
//! What saying it means is the caller's: `fanalor-core` logs it natively
//! and puts it in the page's status line on the web.
//! [`GpuContext::take_unsaid_loss`] hands it out exactly once, so it is said
//! once however many frames come after.

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use super::GpuContext;

/// Why the device went, as the lost callback gave it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceLoss {
    /// `Destroyed` when `destroy` was called on it — by the engine, a test,
    /// or a browser that took it back — else `Unknown`.
    pub reason: wgpu::DeviceLostReason,
    /// The driver's or the browser's own words.
    pub message: String,
}

impl fmt::Display for DeviceLoss {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the GPU device was lost ({:?})", self.reason)?;
        if !self.message.is_empty() {
            write!(f, ": {}", self.message)?;
        }
        Ok(())
    }
}

/// Whether a device was lost, shared between its callback and its context.
#[derive(Debug, Default)]
pub(crate) struct Lost {
    /// Set by the callback; read on every frame, so a load, not a lock.
    lost: AtomicBool,
    /// Whether the loss was handed out to be said.
    said: AtomicBool,
    loss: Mutex<Option<DeviceLoss>>,
}

impl Lost {
    /// Records `device`'s loss into a new record, and answers the record.
    pub(crate) fn install(device: &wgpu::Device) -> Arc<Self> {
        let lost = Arc::new(Self::default());
        let record = Arc::clone(&lost);
        device.set_device_lost_callback(move |reason, message| {
            record.record(DeviceLoss { reason, message });
        });
        lost
    }

    /// Records `loss`. wgpu calls the callback once (it takes it to call
    /// it); were a second to come, the first is kept.
    pub(super) fn record(&self, loss: DeviceLoss) {
        let mut slot = self.loss.lock().unwrap_or_else(PoisonError::into_inner);
        if slot.is_none() {
            *slot = Some(loss);
        }
        self.lost.store(true, Ordering::Release);
    }

    /// Whether the device is gone.
    pub(crate) fn is_lost(&self) -> bool {
        self.lost.load(Ordering::Acquire)
    }

    fn loss(&self) -> Option<DeviceLoss> {
        self.loss
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn take_unsaid(&self) -> Option<DeviceLoss> {
        if !self.is_lost() || self.said.swap(true, Ordering::AcqRel) {
            return None;
        }
        self.loss()
    }
}

impl GpuContext {
    /// Whether the device was lost: nothing drawn with it shows any more,
    /// and the frame's caller should stop drawing (the game can go on).
    pub fn is_lost(&self) -> bool {
        self.lost.is_lost()
    }

    /// Why the device was lost, once it has been; `None` while it lives.
    pub fn loss(&self) -> Option<DeviceLoss> {
        self.lost.loss()
    }

    /// The loss, to the first caller after it happened; `None` to every
    /// other, and while the device lives — so whoever says it says it once.
    pub fn take_unsaid_loss(&self) -> Option<DeviceLoss> {
        self.lost.take_unsaid()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_destroyed_device_is_lost_after_one_poll_and_said_once() {
        let Some(gpu) = GpuContext::headless(4, 4) else {
            eprintln!("no adapter: skipping");
            return;
        };
        assert!(!gpu.is_lost(), "a new device lives");
        assert_eq!(gpu.take_unsaid_loss(), None, "nothing to say yet");

        gpu.device().destroy();
        // wgpu-core marks the device invalid at once and calls the lost
        // callback from the next poll that finds its queue empty.
        let _ = gpu.poll(wgpu::PollType::Poll);

        assert!(gpu.is_lost(), "lost after 1 poll");
        let loss = gpu.loss().expect("a lost device has a loss");
        assert_eq!(loss.reason, wgpu::DeviceLostReason::Destroyed);
        assert_eq!(
            gpu.take_unsaid_loss().map(|l| l.reason),
            Some(wgpu::DeviceLostReason::Destroyed),
            "handed out the first time"
        );
        assert_eq!(gpu.take_unsaid_loss(), None, "and never again");
    }

    #[test]
    fn a_second_loss_keeps_the_first() {
        let lost = Lost::default();
        lost.record(DeviceLoss {
            reason: wgpu::DeviceLostReason::Unknown,
            message: "first".to_owned(),
        });
        lost.record(DeviceLoss {
            reason: wgpu::DeviceLostReason::Destroyed,
            message: "second".to_owned(),
        });
        assert_eq!(lost.loss().map(|l| l.message), Some("first".to_owned()));
    }
}
