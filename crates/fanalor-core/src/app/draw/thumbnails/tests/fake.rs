//! A painter with no app behind it: each draw answered as a test says,
//! each picture an id, what was drawn and freed recorded — for what
//! [`AssetThumbnails::update`] decides, apart from what it draws.

use std::path::{Path, PathBuf};

use fanalor_assets::AssetPath;

use crate::app::draw::thumbnails::update::{Painter, Unpainted};
use crate::app::draw::thumbnails::{AssetThumbnails, Kind, Picture, SIZE};
use crate::ui::TextureId;

/// How a draw is answered, by the path drawn.
pub type Answer = Box<dyn FnMut(&AssetPath) -> Result<Vec<u8>, Unpainted>>;

/// The painter.
pub struct Fake {
    root: PathBuf,
    /// Whether there is a device to show pictures on.
    pub device: bool,
    answer: Answer,
    /// Every draw, in order.
    pub drawn: Vec<AssetPath>,
    /// Every id let go of, in order.
    pub freed: Vec<TextureId>,
    next: u64,
}

impl Fake {
    /// A painter on the asset root `root`, with a device, answering every
    /// draw with `answer`.
    pub fn new(root: &Path, answer: Answer) -> Self {
        Self {
            root: root.to_path_buf(),
            device: true,
            answer,
            drawn: Vec::new(),
            freed: Vec::new(),
            next: 0,
        }
    }

    /// A painter drawing every picture: see [`Fake::new`].
    pub fn drawing(root: &Path) -> Self {
        Self::new(root, Box::new(|_| Ok(opaque())))
    }

    /// How many times `path` was drawn.
    pub fn draws_of(&self, path: &AssetPath) -> usize {
        self.drawn.iter().filter(|p| *p == path).count()
    }
}

impl Painter for Fake {
    fn root(&self) -> PathBuf {
        self.root.clone()
    }

    fn can_show(&mut self) -> bool {
        self.device
    }

    fn draw(&mut self, path: &AssetPath, _kind: Kind) -> Result<Vec<u8>, Unpainted> {
        self.drawn.push(path.clone());
        (self.answer)(path)
    }

    fn show(&mut self, _rgba: &[u8]) -> Option<Picture> {
        if !self.device {
            return None;
        }
        self.next += 1;
        Some(Picture {
            _kept: Box::new(()),
            id: TextureId::User(self.next),
        })
    }

    fn free(&mut self, id: TextureId) {
        self.freed.push(id);
    }
}

/// An opaque black picture, [`SIZE`] a side.
pub fn opaque() -> Vec<u8> {
    [0, 0, 0, 255].repeat((SIZE * SIZE) as usize)
}

/// One frame: `paths` asked for, then the update. Answers the asks' ids.
pub fn tick(
    thumbnails: &mut AssetThumbnails,
    painter: &mut Fake,
    paths: &[AssetPath],
) -> Vec<Option<TextureId>> {
    let ids = paths.iter().map(|p| thumbnails.ask(p)).collect();
    thumbnails.update(painter);
    ids
}

/// `count` sound files named `<stem><n>.wav` under `assets/<folder>`,
/// each `bytes` long (sparse) — what [`Kind::Sound`] keys; nothing reads
/// them as sound, the fake draws.
pub fn sounds(assets: &Path, folder: &str, stem: &str, count: usize, bytes: u64) -> Vec<AssetPath> {
    std::fs::create_dir_all(assets.join(folder)).expect("the folder");
    (0..count)
        .map(|n| {
            let path = format!("{folder}/{stem}{n:03}.wav");
            let file = std::fs::File::create(assets.join(&path)).expect("made");
            file.set_len(bytes).expect("sized");
            AssetPath::new(&path).expect("valid")
        })
        .collect()
}
