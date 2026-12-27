//! Every query answers what the walk over every collider answered, to the
//! last bit and in the same order, whatever happened since the step.

pub(super) mod reference;
mod script;

/// The same random game played twice from the same seed, once with every
/// query looking only near it and once walking the whole world, compared
/// answer by answer. The characters move and push by what their queries
/// answered, so an answer that differs leads the two apart from there.
#[test]
fn a_game_plays_out_as_it_did_when_every_query_walked_the_world() {
    let (mut answers, mut found) = (0, 0);
    for seed in 1..=60 {
        let near = script::play(seed);
        let walked = reference::walking(|| script::play(seed));
        for (nth, (near, walked)) in near.iter().zip(&walked).enumerate() {
            assert_eq!(near, walked, "seed {seed}, answer {nth}");
        }
        assert_eq!(near.len(), walked.len(), "seed {seed}");
        answers += near.len();
        found += near.iter().filter(|a| a.contains("Entity")).count();
    }
    // Not a game of empty rooms.
    assert!(found > 20_000, "{found} of {answers} found something");
}
