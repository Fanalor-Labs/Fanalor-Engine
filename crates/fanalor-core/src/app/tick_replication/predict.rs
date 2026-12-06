//! A client's own entity predicted from the fixed tick: `tick.predict`.

use fanalor_ecs::{Entity, World};
use fanalor_replication::Prediction;
use serde::Serialize;

use crate::app::Tick;

impl Tick<'_> {
    /// Steps `prediction` for this client's own entity: reconciles it with
    /// the newest server state, then moves it by `input` through
    /// `simulate` and sends the input. Call it from the fixed tick, once a
    /// step. `None` off a replicating client, or before the server has
    /// sent the entity this client owns.
    ///
    /// See [`Prediction`] for what `simulate` must promise.
    pub fn predict<I: Serialize>(
        &mut self,
        prediction: &mut Prediction<I>,
        input: I,
        simulate: impl FnMut(&mut World, Entity, &I, f32),
    ) -> Option<Entity> {
        let client = self.net.replication_mut()?.client_mut()?;
        prediction.step(
            self.world,
            client,
            self.registry,
            input,
            self.delta,
            simulate,
        )
    }
}
