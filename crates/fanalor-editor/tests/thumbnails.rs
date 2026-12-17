//! The asset browser's thumbnails through the bridge (stage 183): a
//! folder of prefabs searched for, each drawn alone in a side world, one
//! a frame, and kept on disk; the editor started again on the project
//! reads them all back in the first frame they are asked for, drawing
//! none.
//!
//! Launches the editor, so it needs a display and a GPU adapter; ignored by
//! default. Under Xvfb with a software Vulkan driver:
//!
//!   xvfb-run -a cargo test -p fanalor-editor --test thumbnails -- --ignored

mod common;

use std::path::Path;
use std::time::{Duration, Instant};

use common::{call, launch, project, wait_for_scene, Editor};
use fanalor_bridge::{BridgeClient, Command};
use fanalor_scene::format::VERSION;
use fanalor_scene::{Name, Sprite2D, Transform2D};
use serde_json::Value;

/// How many prefabs the project holds: fewer than a row of the browser's
/// panel at the editor's first size, so every tile is on screen.
const COUNT: u64 = 8;

/// Prefabs of one sprite each, a colour apiece.
fn prefabs(assets: &Path) {
    std::fs::create_dir_all(assets.join("prefabs")).expect("the folder");
    for n in 0..COUNT {
        let shade = n as f32 / COUNT as f32;
        let text = format!(
            r#"(version: {VERSION}, entities: [(id: "019fe500-0000-7000-8000-0000000b{n:04}", components: {{"{name}": "P{n}", "{transform}": (translation:(0.0,0.0),rotation:0.0,scale:(1.0,1.0)), "{sprite}": (color:({shade},0.5,{inverse},1.0),sort_order:0)}})])"#,
            name = Name::NAME,
            transform = Transform2D::NAME,
            sprite = Sprite2D::NAME,
            inverse = 1.0 - shade,
        );
        std::fs::write(assets.join(format!("prefabs/p{n:02}.prefab.ron")), text).expect("written");
    }
}

/// The prefabs searched for, then the thumbnails' counts once every one
/// shows a picture.
fn shown(editor: &Editor, client: &mut BridgeClient) -> Value {
    let found = call(
        client,
        Command::AssetSearch {
            query: "t:prefab".into(),
        },
    );
    assert_eq!(
        found["matches"].as_array().map(Vec::len),
        Some(COUNT as usize)
    );
    let start = Instant::now();
    loop {
        let stats = call(client, Command::Thumbnails);
        if stats["shown"].as_u64() == Some(COUNT) {
            return stats;
        }
        assert!(
            start.elapsed() < Duration::from_secs(60),
            "{stats} after a minute; the editor logged:\n{}",
            editor.log()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
#[ignore = "launches the editor: needs a display and a GPU adapter"]
fn prefab_thumbnails_are_drawn_one_a_frame_then_read_back_from_disk() {
    let (dir, assets) = project("thumbnails");
    prefabs(&assets);

    let (editor, mut client) = launch(&assets);
    wait_for_scene(&mut client);
    let first = shown(&editor, &mut client);
    assert_eq!(first["drawn"], COUNT, "{first}");
    assert_eq!(first["read"], 0, "{first}");
    assert_eq!(first["most_drawn_in_a_frame"], 1, "{first}");
    let span = first["last_shown"].as_u64().expect("shown")
        - first["first_asked"].as_u64().expect("asked")
        + 1;
    assert!(span >= COUNT, "one a frame: {COUNT} in {span} frames");
    let kept = std::fs::read_dir(dir.join(".fanalor/thumbnails"))
        .expect("the cache folder")
        .flatten()
        .filter(|f| f.path().extension().is_some_and(|e| e == "png"))
        .count();
    assert_eq!(kept as u64, COUNT, "one file a picture");
    drop(editor);

    let (editor, mut client) = launch(&assets);
    wait_for_scene(&mut client);
    let again = shown(&editor, &mut client);
    assert_eq!(again["drawn"], 0, "{again}");
    assert_eq!(again["read"], COUNT, "{again}");
    assert_eq!(
        again["last_shown"], again["first_asked"],
        "all read in the first frame they were asked for: {again}"
    );
}
