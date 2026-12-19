//! Polling the Hub on a clock of its own, not the window's frames: a
//! window that is minimised or hidden may draw no frame for as long as it
//! stays so, and a build that ends then must still launch its editor and
//! start the next waiting task.

use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

/// Calls `poll` on `shared` every `every` on a thread of its own, until
/// `shared` is dropped everywhere else.
pub fn keep_polling<T: Send + 'static>(
    shared: &Arc<Mutex<T>>,
    every: Duration,
    poll: fn(&mut T),
) -> std::io::Result<JoinHandle<()>> {
    let weak = Arc::downgrade(shared);
    std::thread::Builder::new()
        .name("hub poller".to_owned())
        .spawn(move || loop {
            std::thread::sleep(every);
            let Some(shared) = weak.upgrade() else {
                return;
            };
            match shared.lock() {
                Ok(mut value) => poll(&mut value),
                Err(_) => return,
            };
        })
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    #[test]
    fn a_value_is_polled_with_no_frame_and_its_poller_ends_with_it_within_1_s() {
        let shared = Arc::new(Mutex::new(0_u32));
        let poller =
            keep_polling(&shared, Duration::from_millis(5), |n| *n += 1).expect("a thread");
        let start = Instant::now();
        while shared.lock().map(|n| *n).unwrap_or(0) < 3 {
            assert!(start.elapsed() < Duration::from_secs(5), "never polled");
            std::thread::sleep(Duration::from_millis(5));
        }
        drop(shared);
        let start = Instant::now();
        while !poller.is_finished() {
            assert!(
                start.elapsed() < Duration::from_secs(1),
                "the poller outlived it"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}
