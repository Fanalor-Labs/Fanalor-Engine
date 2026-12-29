//! The predicted entity as each frame draws it, on a screen quicker than
//! the fixed step: as its last step left it, whatever the server has said
//! since — and as the server says where nobody predicts it any more.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use fanalor_core::net::{Conditioned, LinkConditions, MemoryNetwork, NetConfig, NetEvent, PeerId};
use fanalor_core::replication::{NetOwner, Prediction, ReplicationConfig};
use fanalor_core::{App, Headless, Net};
use fanalor_ecs::{Entity, World};
use fanalor_scene::{ComponentRegistry, Replicated, SceneId, Transform2D};
use serde::{Deserialize, Serialize};

const FRAME: f32 = 1.0 / 60.0;
/// Steps a blow lasts.
const BLOW: u32 = 30;

/// Counts down in `simulate`: a step taken back is seen as a rise.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
struct Blow {
    left: u32,
}

/// The server's alone: no `simulate` writes it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
struct Score {
    points: u32,
}

/// On the entity while its blow lasts: put on and taken off by `simulate`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
struct Striking {}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
struct Press {
    strike: bool,
}

fn act(world: &mut World, entity: Entity, press: &Press, _step: f32) {
    let Some(blow) = world.get_mut::<Blow>(entity) else {
        return;
    };
    blow.left = match blow.left {
        0 if press.strike => BLOW,
        left => left.saturating_sub(1),
    };
    if blow.left > 0 {
        world.insert(entity, Striking {});
    } else {
        world.remove::<Striking>(entity);
    }
}

fn spawn_player(world: &mut World, peer: PeerId) {
    let player = world.spawn();
    world.insert(player, SceneId::new());
    world.insert(player, Transform2D::default());
    world.insert(player, Blow::default());
    world.insert(player, Score::default());
    world.insert(player, Replicated::with_priority(4.0));
    world.insert(player, NetOwner(peer));
}

/// `every`: the steps from one snapshot to the next.
fn app(every: u32) -> App {
    let mut registry = ComponentRegistry::with_defaults();
    registry.register::<Blow>("Blow").replicated();
    registry.register::<Score>("Score").replicated();
    registry.register::<Striking>("Striking").replicated();
    App::default()
        .with_registry(registry)
        .with_replication(ReplicationConfig::default().with_snapshot_interval(every))
}

/// A server and a client over a link of 10 ms and 5 of jitter each way.
struct Match {
    server: Headless,
    client: Headless,
    prediction: Rc<RefCell<Prediction<Press>>>,
    /// Whether the client's fixed step predicts.
    predicts: Rc<Cell<bool>>,
    strike: Rc<Cell<bool>>,
    /// Seconds of server steps owed to the client's frames.
    owed: f32,
    /// How much faster than the client's clock the server's goes: with the
    /// two in step a snapshot would only ever come in a frame with a step.
    ahead: f32,
}

impl Match {
    fn new(ahead: f32) -> Self {
        Self::sending(ahead, 1)
    }

    fn sending(ahead: f32, every: u32) -> Self {
        let network = MemoryNetwork::new();
        let link = |seed| {
            let conditions = LinkConditions {
                latency: Duration::from_millis(10),
                jitter: Duration::from_millis(5),
                loss: 0.0,
                duplicate: 0.0,
                bandwidth: 0,
            };
            Conditioned::new(network.endpoint(), conditions, seed)
        };
        let host = link(1);
        let address = host.inner().address();
        let mut server = Headless::new(
            app(every)
                .with_update(|tick| {
                    for event in tick.net.events().to_vec() {
                        if let NetEvent::Connected(peer) = event {
                            spawn_player(tick.world, peer);
                        }
                    }
                })
                .with_fixed_update(|tick| {
                    let players: Vec<(Entity, PeerId)> = tick
                        .world
                        .query::<NetOwner>()
                        .map(|(entity, owner)| (entity, owner.0))
                        .collect();
                    for (entity, peer) in players {
                        if let Some(press) = tick.net.input::<Press>(peer) {
                            act(tick.world, entity, &press, tick.delta);
                        }
                    }
                }),
        );
        server.net_mut().host_on(host, NetConfig::default());

        let prediction = Rc::new(RefCell::new(Prediction::new()));
        let (predicts, strike) = (Rc::new(Cell::new(true)), Rc::new(Cell::new(false)));
        let (mine, on, pressed) = (prediction.clone(), predicts.clone(), strike.clone());
        let mut client = Headless::new(app(every).with_fixed_update(move |tick| {
            if on.get() {
                let press = Press {
                    strike: pressed.get(),
                };
                tick.predict(&mut mine.borrow_mut(), press, act);
            }
        }));
        client
            .net_mut()
            .join_on(link(2), address, NetConfig::default());
        let mut it = Self {
            server,
            client,
            prediction,
            predicts,
            strike,
            owed: 0.0,
            ahead,
        };
        for _ in 0..60 {
            it.frame(FRAME);
        }
        it
    }

    /// One frame of the client, `delta` long, the server at its 60 steps.
    fn frame(&mut self, delta: f32) {
        self.owed += delta * (1.0 + self.ahead);
        while self.owed >= FRAME {
            self.server.step(1, FRAME);
            self.owed -= FRAME;
        }
        self.client.step(1, delta);
    }

    fn mine(&self) -> Entity {
        let prediction = self.prediction.borrow();
        prediction.entity().expect("the server sent our player")
    }

    fn theirs(&self) -> Entity {
        let peer = self.client.net().local_id().expect("joined");
        Net::owned_by(self.server.world(), peer).expect("the server's copy")
    }

    fn points(&self) -> u32 {
        let world = self.client.world();
        world.get::<Score>(self.mine()).expect("a score").points
    }
}

#[test]
fn a_frame_with_no_step_draws_what_the_last_step_left() {
    for (frames, ahead) in [(75.0, 0.003), (75.0, -0.003), (144.0, 0.001)] {
        let mut game = Match::new(ahead);
        let me = game.mine();
        let (mut steps, mut without, mut taken_back) = (0, 0, Vec::new());
        let mut was = (0, false);
        let mut blows = 0;
        for nth in 0..(12.0 * frames) as u32 {
            game.strike.set(nth % 50 < 20);
            let before = game.prediction.borrow().tick();
            game.frame(1.0 / frames);
            let world = game.client.world();
            let now = (
                world.get::<Blow>(me).expect("a blow").left,
                world.get::<Striking>(me).is_some(),
            );
            if game.prediction.borrow().tick() == before {
                without += 1;
                if now != was {
                    taken_back.push((nth, was, now));
                }
            } else {
                steps += 1;
                blows += u32::from(now.0 == BLOW);
            }
            was = now;
        }
        assert!(steps > 600 && without > 100, "{steps} steps, {without}");
        assert!(blows > 10, "{blows} blows struck");
        assert!(
            taken_back.is_empty(),
            "at {frames} a second, {} of {without} frames with no step changed it: {:?}",
            taken_back.len(),
            &taken_back[..taken_back.len().min(4)]
        );
        // And the server's word is still taken: they agree in the end.
        game.strike.set(false);
        for _ in 0..90 {
            game.frame(FRAME);
        }
        let theirs = *game.server.world().get::<Blow>(game.theirs()).expect("one");
        assert_eq!(*game.client.world().get::<Blow>(me).expect("one"), theirs);
        assert!(game.client.world().get::<Striking>(me).is_none());
        assert!(game.prediction.borrow().stats().corrections > 100);
    }
}

#[test]
fn what_only_the_server_writes_comes_with_the_next_step() {
    let mut game = Match::new(0.003);
    let theirs = game.theirs();
    game.server.world_mut().insert(theirs, Score { points: 7 });
    for _ in 0..20 {
        game.frame(1.0 / 144.0);
    }
    assert_eq!(game.points(), 7);
    // Taken off there: taken off here, by a step.
    game.server.world_mut().remove::<Score>(theirs);
    for _ in 0..20 {
        game.frame(1.0 / 144.0);
    }
    let me = game.mine();
    assert!(game.client.world().get::<Score>(me).is_none());
}

#[test]
fn a_game_that_stops_predicting_still_hears_the_server() {
    // Dead, or in a menu: its fixed tick calls no `predict`, and what the
    // server says once, and never again, is not lost.
    let mut game = Match::new(0.003);
    game.predicts.set(false);
    for _ in 0..3 {
        game.frame(FRAME);
    }
    let (me, theirs) = (game.mine(), game.theirs());
    game.server.world_mut().insert(theirs, Score { points: 9 });
    for _ in 0..30 {
        game.frame(FRAME);
    }
    assert_eq!(game.points(), 9);
    game.server.world_mut().remove::<Score>(theirs);
    for _ in 0..30 {
        game.frame(FRAME);
    }
    assert!(game.client.world().get::<Score>(me).is_none());
    // And goes on from there when it predicts again.
    game.server.world_mut().insert(theirs, Score { points: 11 });
    game.predicts.set(true);
    game.strike.set(true);
    for _ in 0..30 {
        game.frame(FRAME);
    }
    assert_eq!(game.points(), 11);
    assert!(game.client.world().get::<Striking>(me).is_some());
}

/// The client's half of the replication, as a game reaches it.
fn replication(game: &mut Match) -> &mut fanalor_core::replication::ReplicationClient {
    let replication = game.client.net_mut().replication_mut().expect("on");
    replication.client_mut().expect("a client")
}

#[test]
fn a_game_that_takes_its_own_corrections_has_the_rest_as_it_comes() {
    let mut game = Match::new(0.003);
    game.predicts.set(false);
    // Its own prediction from here on: nobody else has claimed the entity.
    let id = replication(&mut game).owned().map(|(id, _)| id);
    replication(&mut game).set_predicted(None);
    replication(&mut game).set_predicted(id);
    let theirs = game.theirs();
    let me = game.mine();
    let mut taken = 0;
    for points in 0..30 {
        game.server.world_mut().insert(theirs, Score { points });
        game.frame(1.0 / 144.0);
        let Some(correction) = replication(&mut game).take_correction() else {
            continue;
        };
        taken += 1;
        let score = correction.state.iter().find(|(it, _)| it.name == "Score");
        let (score, said) = score.expect("the server's has one");
        let registry = game.client.registry();
        let shown = registry.encode_replicated(*score, game.client.world(), me);
        let shown = shown.expect("one here").expect("it encodes");
        assert_eq!(shown[..], said[..], "correction {taken}");
    }
    assert!(taken > 5, "{taken} corrections");
    assert!(game.points() > 5);
}

#[test]
fn the_last_word_on_a_body_left_for_another_is_not_lost() {
    // Snapshots far enough apart for each to be acknowledged before the
    // next: what is said once is not said again.
    for frames in [60.0, 144.0] {
        let mut game = Match::sending(0.003, 3);
        let (old, theirs) = (game.mine(), game.theirs());
        let world = game.server.world_mut();
        let peer = world.remove::<NetOwner>(theirs).expect("it was owned");
        world.insert(theirs, Score { points: 42 });
        world.remove::<Blow>(theirs);
        spawn_player(world, peer.0);
        for _ in 0..60 {
            game.frame(1.0 / frames);
        }
        assert_ne!(game.mine(), old, "it predicts its new body");
        let world = game.client.world();
        assert_eq!(world.get::<Score>(old), Some(&Score { points: 42 }));
        assert!(world.get::<Blow>(old).is_none());
    }
}

#[test]
fn a_player_made_again_is_whole_from_its_first_frame() {
    // Predicting, not, and with no step at all, as while a level loads.
    for (predicts, steps) in [(true, true), (false, true), (true, false)] {
        let mut game = Match::new(0.003);
        game.predicts.set(predicts);
        game.client.set_simulating(steps);
        let (old, theirs) = (game.mine(), game.theirs());
        game.client.world_mut().despawn(old);
        let mut seen = 0;
        for points in 0..100 {
            // Something to say of it, for the client to find it gone.
            game.server.world_mut().insert(theirs, Score { points });
            game.frame(1.0 / 144.0);
            let me = replication(&mut game).owned().map(|(_, entity)| entity);
            let world = game.client.world();
            if let Some(me) = me.filter(|&me| world.is_alive(me)) {
                seen += 1;
                assert!(world.get::<Transform2D>(me).is_some(), "frame {seen}");
                assert!(world.get::<Score>(me).is_some(), "frame {seen}");
            }
        }
        assert!(
            seen > 50,
            "{seen} frames, predicting: {predicts}, stepping: {steps}"
        );
    }
}

#[test]
fn a_player_nobody_predicts_stays_where_the_game_puts_it() {
    // A death camera, a cutscene: the game moves its own, and the server's
    // word on where it is waits for a correction, however long.
    let mut game = Match::new(0.003);
    game.predicts.set(false);
    let (me, theirs) = (game.mine(), game.theirs());
    let at = |x| Transform2D {
        translation: fanalor_render::glam::Vec2::new(x, 0.0),
        ..Transform2D::default()
    };
    game.client.world_mut().insert(me, at(100.0));
    for nth in 0..60 {
        game.server.world_mut().insert(theirs, at(nth as f32));
        game.frame(FRAME);
    }
    let there = game.client.world().get::<Transform2D>(me).expect("placed");
    assert_eq!(there.translation.x, 100.0);
}

#[test]
fn a_step_that_does_not_predict_hears_at_once() {
    let mut game = Match::new(0.003);
    let theirs = game.theirs();
    game.predicts.set(false);
    game.frame(FRAME);
    // From the first step not predicted on, a value is in the world in the
    // frame it comes, not after a wait: 10 ms, 5 of jitter and a frame.
    game.server.world_mut().insert(theirs, Score { points: 3 });
    for _ in 0..4 {
        game.frame(FRAME);
    }
    assert_eq!(game.points(), 3);
}

#[test]
fn a_paused_game_hears_the_server_after_a_moment() {
    // No step runs, so none says it did not predict.
    let mut game = Match::new(0.003);
    let theirs = game.theirs();
    game.server.world_mut().insert(theirs, Score { points: 5 });
    game.client.set_simulating(false);
    for _ in 0..8 {
        game.frame(FRAME);
    }
    assert_eq!(game.points(), 0, "it waits for a step");
    for _ in 0..20 {
        game.frame(FRAME);
    }
    assert_eq!(game.points(), 5);
}
