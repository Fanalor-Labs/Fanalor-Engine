//! The bus table and each bus's volume, as the game sets them.

use std::time::Duration;

use super::Audio;
use crate::bus::{BusId, Buses};
use crate::command::Command;

impl Audio {
    /// The bus called `name`, registering it at unity if nothing has named it
    /// yet — see [`Buses::id`] on why registering.
    pub fn bus(&mut self, name: &str) -> BusId {
        self.buses.id(name)
    }

    /// The bus table, in id order.
    pub fn buses(&self) -> &Buses {
        &self.buses
    }

    /// The bus table, for a caller resolving several names at once.
    pub fn buses_mut(&mut self) -> &mut Buses {
        &mut self.buses
    }

    /// Slides `bus` to `volume` over `over`.
    ///
    /// Linear gain, like every volume here. [`BusId::MASTER`] is the master
    /// volume: everything, after every other bus.
    pub fn set_bus_volume(&mut self, bus: BusId, volume: f32, over: Duration) {
        let Some(slot) = self.bus_volumes.get_mut(bus.index()) else {
            return;
        };
        // Guarded the way the mixer's own ramp guards it, so the mirror never
        // reports a volume the speakers are not getting.
        *slot = if volume.is_finite() {
            volume.max(0.0)
        } else {
            0.0
        };
        self.send(Command::SetBusVolume { bus, volume, over });
    }

    /// The volume `bus` was last set to — its target, not where a fade in
    /// progress has got to.
    pub fn bus_volume(&self, bus: BusId) -> f32 {
        self.bus_volumes.get(bus.index()).copied().unwrap_or(1.0)
    }
}
