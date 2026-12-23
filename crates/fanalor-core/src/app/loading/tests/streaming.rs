//! A camera walked across a generated world: regions come and go around it,
//! the world stays small, and no frame's load work runs over its budget.

use std::collections::HashSet;
use std::path::Path;
use std::time::Duration;

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec2;
use fanalor_scene::{Camera2D, Name, Persistent, StreamingAnchor, Transform2D, WorldRegions};
use fanalor_testkit::scratch_root;

use super::{path, run_frame, tag_of, write_grid, BudgetCheck};
use crate::app::App;

const COLUMNS: u32 = 24;
const ROWS: u32 = 4;
const CELL: f32 = 16.0;
const PER_REGION: usize = 60;
const RADIUS: f32 = 20.0;
const MARGIN: f32 = 6.0;

/// The world file, rewritten with this test's radius and margin.
fn world_root() -> (fanalor_testkit::Scratch, fanalor_assets::AssetPath) {
    let root = scratch_root();
    let file = write_grid(&root, COLUMNS, ROWS, CELL, PER_REGION);
    let mut world = WorldRegions::read(&root, &file).expect("reads");
    world.load_radius = RADIUS;
    world.unload_margin = MARGIN;
    std::fs::write(
        root.join(file.as_str()),
        world.to_ron().expect("serialises"),
    )
    .expect("writes");
    (root, file)
}

/// The region tags among the world's names.
fn regions_in(world: &World) -> HashSet<String> {
    world
        .query::<Name>()
        .filter_map(|(_, name)| name.as_str().split_once('/').map(|(tag, _)| tag.to_owned()))
        .collect()
}

/// How many regions are within `reach` of `at`.
fn regions_within(world: &WorldRegions, at: Vec2, reach: f32) -> usize {
    world
        .regions
        .iter()
        .filter(|region| region.distance_to(at) <= reach)
        .count()
}

/// Walks an anchored camera along the middle of the world, west to east,
/// checking every frame; returns the regions that were ever in.
///
/// The camera steps on only once every region within its reach has been
/// in. The engine promises that a region within an anchor's reach loads,
/// not how soon: the reads run on workers, and a worker preempted for a
/// tenth of a second — on a loaded CI runner — is outrun by a camera that
/// crosses a region's reach in about a hundred frames, a millisecond each
/// here. Those loads are cancelled as the camera leaves, as they should
/// be, and the region is never in. So the walk goes at the loader's pace:
/// it steps every frame but holds wherever a region has come within reach
/// and is not in yet — a frame or two each time with workers, longer behind
/// a stalled one — and fails the moment it has held more frames in all
/// than it has steps (see below).
///
/// Held frames count towards the budget check like any other: a held frame
/// still spawns what has been read, and the preemption the check allows
/// for one frame in twenty strikes a held frame as often as a moving one.
fn walk(
    app: &mut App,
    root: &Path,
    file: &fanalor_assets::AssetPath,
    camera: Entity,
) -> HashSet<String> {
    let regions = WorldRegions::read(root, file).expect("reads");
    let total = COLUMNS as usize * ROWS as usize * PER_REGION;
    let y = CELL * ROWS as f32 / 2.0;
    let speed = 0.4;
    let steps = (CELL * COLUMNS as f32 / speed).round() as usize;
    // Most frames the walk may hold, all spots together. Measured: 50–90
    // on an idle machine, ~110 with the crate's whole suite in parallel —
    // a frame or two each time a region comes within reach. A worker
    // stalled 150–300 ms holds ~150–300 frames, once: ~300 measured with
    // a 150 ms stall every second throughout, ~560 with a 300 ms one. As
    // many as there are steps (960, ~10× idle) covers that and fails a
    // loader that is slow on every read — 100 ms a read holds thousands —
    // or that moves only while its anchor stands still, and stops a
    // stalled walk within seconds, not after the whole world.
    let most_held = steps;
    let mut held = 0;
    let mut seen = HashSet::new();
    let mut most = 0;
    let mut frame = 0;
    let mut budget = BudgetCheck::default();
    for step in 0..=steps {
        let at = Vec2::new(step as f32 * speed, y);
        app.world.insert(camera, Transform2D::from_translation(at));
        loop {
            run_frame(app);
            budget.frame(&app.load_stats());

            // Bounded: never more than what a radius plus margin (and the
            // cell an anchor has just walked out of) can hold.
            let bound = regions_within(&regions, at, RADIUS + MARGIN + CELL) * PER_REGION;
            let count = app.world.entity_count() - 1;
            assert!(
                count <= bound,
                "frame {frame}: {count} entities, more than {bound}"
            );
            most = most.max(count);
            seen.extend(regions_in(&app.world));
            frame += 1;

            let late: Vec<String> = regions
                .regions
                .iter()
                .filter(|region| region.distance_to(at) <= RADIUS)
                .map(tag_of)
                .filter(|tag| !seen.contains(tag))
                .collect();
            if late.is_empty() {
                break;
            }
            held += 1;
            assert!(
                held <= most_held,
                "frame {frame}, step {step} of {steps}: held {held} frames, more than \
                 {most_held}; within reach of {at} and not in yet: {late:?} ({:?})",
                app.streaming()
            );
        }
    }
    budget.finish();
    assert!(
        most * 3 < total,
        "{most} entities at once is not a small part of {total}"
    );
    seen
}

fn anchored_camera(world: &mut World) -> Entity {
    let camera = world.spawn();
    world.insert(camera, Camera2D::new(8.0));
    world.insert(camera, Transform2D::default());
    world.insert(camera, StreamingAnchor::default());
    world.insert(camera, Persistent);
    camera
}

/// Every region the walk passed within reach of.
fn expected_regions(root: &Path, file: &fanalor_assets::AssetPath) -> HashSet<String> {
    let regions = WorldRegions::read(root, file).expect("reads");
    let y = CELL * ROWS as f32 / 2.0;
    regions
        .regions
        .iter()
        .filter(|region| {
            region.distance_to(Vec2::new(
                region.center().x.clamp(0.0, CELL * COLUMNS as f32),
                y,
            )) < RADIUS - 1.0
        })
        .map(tag_of)
        .collect()
}

fn walk_with(workers: Option<usize>) {
    let (root, file) = world_root();
    let mut app = App::default()
        .with_asset_root(&root)
        .with_load_budget(Duration::from_millis(2));
    if let Some(workers) = workers {
        app = app.with_load_workers(workers);
    }
    let camera = anchored_camera(&mut app.world);
    app.stream_world(&file);
    let prefabs_before = app.prefabs().len();

    let seen = walk(&mut app, &root, &file, camera);

    // The walk held until every region within reach of each step was in;
    // this checks the steps themselves covered the world, against the
    // regions near the path worked out from the grid, not the steps.
    let expected = expected_regions(&root, &file);
    let missed: Vec<&String> = expected.difference(&seen).collect();
    assert!(missed.is_empty(), "never loaded: {missed:?}");
    // Region scenes are not cached in the prefab store: what is read is
    // dropped when it is in.
    assert_eq!(app.prefabs().len(), prefabs_before);
    let stats = app.streaming().clone();
    assert_eq!(stats.regions, (COLUMNS * ROWS) as usize);
    assert_eq!(stats.broken, 0);

    // Stopping lets every region go, over frames, within the budget.
    app.stop_streaming();
    let mut budget = BudgetCheck::default();
    for _ in 0..2000 {
        run_frame(&mut app);
        budget.frame(&app.load_stats());
        if app.world.entity_count() == 1 && app.streaming().unloading == 0 {
            break;
        }
    }
    budget.finish();
    assert_eq!(app.world.entity_count(), 1, "only the camera is left");
    assert!(app.world.is_alive(camera));
}

#[test]
fn a_camera_walked_across_the_world_keeps_it_small_and_every_frame_in_budget() {
    walk_with(None);
}

#[test]
fn with_no_workers_the_loads_run_on_the_frame_within_the_budget() {
    // What the web does: no threads, every read and parse a unit.
    walk_with(Some(0));
}

#[test]
fn every_anchor_keeps_its_own_regions_in() {
    let (root, file) = world_root();
    let mut app = App::default()
        .with_asset_root(&root)
        .with_load_budget(Duration::from_secs(1));
    let y = CELL * ROWS as f32 / 2.0;
    for x in [8.0, CELL * COLUMNS as f32 - 8.0] {
        let anchor = app.world.spawn();
        app.world
            .insert(anchor, Transform2D::from_translation(Vec2::new(x, y)));
        app.world.insert(anchor, StreamingAnchor::with_radius(4.0));
    }
    app.stream_world(&file);
    for _ in 0..200 {
        run_frame(&mut app);
    }
    let regions = regions_in(&app.world);
    let first_column: HashSet<String> = (0..ROWS).map(|r| format!("r0_{r}")).collect();
    let last = COLUMNS - 1;
    let last_column: HashSet<String> = (0..ROWS).map(|r| format!("r{last}_{r}")).collect();
    assert!(
        regions.iter().any(|r| first_column.contains(r)),
        "{regions:?}"
    );
    assert!(
        regions.iter().any(|r| last_column.contains(r)),
        "{regions:?}"
    );
    assert!(!regions.contains("r7_1"), "nothing in between: {regions:?}");
}

#[test]
fn with_no_anchor_the_active_camera_is_one() {
    let (root, file) = world_root();
    let mut app = App::default()
        .with_asset_root(&root)
        .with_load_budget(Duration::from_secs(1));
    let camera = app.world.spawn();
    app.world.insert(camera, Camera2D::new(8.0));
    app.world
        .insert(camera, Transform2D::from_translation(Vec2::new(8.0, 8.0)));
    app.stream_world(&file);
    for _ in 0..100 {
        run_frame(&mut app);
    }
    assert!(regions_in(&app.world).contains("r0_0"));
    assert!(!regions_in(&app.world).contains("r10_0"));
}

#[test]
fn a_world_file_that_will_not_read_streams_nothing() {
    let root = scratch_root();
    let mut app = App::default().with_asset_root(&root);
    anchored_camera(&mut app.world);
    app.stream_world(&path("missing.world.ron"));
    run_frame(&mut app);
    assert_eq!(app.streaming().world, None);
    assert_eq!(app.world.entity_count(), 1);
}

#[test]
fn a_broken_region_is_left_out_and_the_rest_load() {
    let (root, file) = world_root();
    std::fs::write(root.join("world/r0_0.ron"), "not a scene").expect("writes");
    let mut app = App::default()
        .with_asset_root(&root)
        .with_load_budget(Duration::from_secs(1));
    let camera = anchored_camera(&mut app.world);
    app.world
        .insert(camera, Transform2D::from_translation(Vec2::new(16.0, 16.0)));
    app.stream_world(&file);
    for _ in 0..100 {
        run_frame(&mut app);
    }
    assert_eq!(app.streaming().broken, 1);
    let regions = regions_in(&app.world);
    assert!(!regions.contains("r0_0"));
    assert!(regions.contains("r1_1"));
}
