//! A client's own entity predicted from the fixed tick: `tick.predict`.

use fanalor_ecs::{Entity, World};
use fanalor_replication::{Pass, Prediction};
use serde::Serialize;

use crate::app::Tick;

impl Tick<'_> {
    /// Steps `prediction` for this client's own entity: reconciles it with
    /// the newest server state, then moves it by `input` through
    /// `simulate` and sends the input. Call it from the fixed tick, once a
    /// step. `None` off a replicating client, or before the server has
    /// sent the entity this client owns.
    ///
    /// A predicted character — a `CharacterBody2D` or `CharacterBody3D` —
    /// put back to the server's state has its contact re-derived there
    /// (`refresh_contact`, a move of nothing) before the replay: no
    /// snapshot carries what its last move touched, and the next
    /// `move_and_slide` reads it to snap and to be carried
    /// ([`Prediction::step_with`]).
    ///
    /// See [`Prediction`] for what `simulate` must promise.
    pub fn predict<I: Serialize>(
        &mut self,
        prediction: &mut Prediction<I>,
        input: I,
        mut simulate: impl FnMut(&mut World, Entity, &I, f32),
    ) -> Option<Entity> {
        self.predict_with_pass(prediction, input, |world, entity, input, step, _| {
            simulate(world, entity, input, step)
        })
    }

    /// [`predict`](Self::predict), with `simulate` told whether it runs
    /// this step's input for the first time or replays an earlier one
    /// after a correction ([`Pass`]): a character that pushes bodies
    /// pushes on the first pass alone, or a replay of N inputs would push
    /// them N times more ([`Prediction::step_with_pass`]).
    pub fn predict_with_pass<I: Serialize>(
        &mut self,
        prediction: &mut Prediction<I>,
        input: I,
        simulate: impl FnMut(&mut World, Entity, &I, f32, Pass),
    ) -> Option<Entity> {
        let client = self.net.replication_mut()?.client_mut()?;
        let physics_3d = self.physics_3d;
        prediction.step_with_pass(
            self.world,
            client,
            self.registry,
            input,
            self.delta,
            |world, entity| {
                fanalor_physics2d::refresh_contact(world, entity);
                fanalor_physics3d::refresh_contact(world, physics_3d, entity);
            },
            simulate,
        )
    }
}
