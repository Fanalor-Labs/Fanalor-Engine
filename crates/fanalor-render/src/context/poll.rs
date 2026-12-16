//! Polling the device, which wgpu makes fatal once the device is lost.
//!
//! wgpu's native frontend panics on any poll error other than a timeout or
//! a wrong submission index (`handle_error_fatal` in `Device::poll`), and a
//! driver that lost the device answers every wait after the loss with just
//! such an error. So every engine poll goes through [`GpuContext::poll`],
//! which polls nothing once the loss is known; `clippy.toml` refuses
//! `wgpu::Device::poll` anywhere else. The poll that is first to meet a
//! driver's loss can still panic inside wgpu, since nothing has said so
//! before it (docs/decisions/165-a-lost-device-stops-the-drawing.md).

use std::fmt;

use super::GpuContext;

/// Why [`GpuContext::poll`] did not finish.
///
/// Non-exhaustive: a 0.6.x patch may add a variant, so a `match` on it outside
/// this crate keeps a `_` arm. One naming every variant does not compile (stage
/// 173b, docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md):
///
/// ```compile_fail
/// use fanalor_render::PollError as E;
///
/// fn every(error: &E) -> u8 {
///     match error {
///         E::DeviceLost | E::Wait(..) => 0,
///     }
/// }
/// ```
#[derive(Debug)]
#[non_exhaustive]
pub enum PollError {
    /// The device is lost: nothing was polled.
    DeviceLost,
    /// The wait did not end as asked; wgpu's reason.
    Wait(wgpu::PollError),
}

impl fmt::Display for PollError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DeviceLost => write!(f, "the GPU device was lost"),
            Self::Wait(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for PollError {}

impl GpuContext {
    /// Polls the device: runs the callbacks of finished work, and waits as
    /// `kind` says. Once the device is lost it polls nothing and answers
    /// [`PollError::DeviceLost`], since wgpu would panic.
    ///
    /// A frame calls it with `PollType::Poll`, which never blocks, so a
    /// destroyed device's loss is noticed even when nothing else polls.
    pub fn poll(&self, kind: wgpu::PollType) -> Result<wgpu::PollStatus, PollError> {
        if self.is_lost() {
            return Err(PollError::DeviceLost);
        }
        #[expect(
            clippy::disallowed_methods,
            reason = "the one engine poll: it checks for a loss first"
        )]
        self.device.poll(kind).map_err(PollError::Wait)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_live_device_polls_and_a_lost_one_is_left_alone() {
        let Some(gpu) = GpuContext::headless(4, 4) else {
            eprintln!("no adapter: skipping");
            return;
        };
        assert!(gpu.poll(wgpu::PollType::wait_indefinitely()).is_ok());

        gpu.device().destroy();
        // The poll that runs the loss's callback.
        assert!(gpu.poll(wgpu::PollType::Poll).is_ok());
        assert!(gpu.is_lost());
        assert!(matches!(
            gpu.poll(wgpu::PollType::wait_indefinitely()),
            Err(PollError::DeviceLost)
        ));
    }
}
