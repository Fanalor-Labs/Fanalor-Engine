//! A model's animation by label: `hero.glb#Animation0`, by the file's
//! index, or `hero.glb#Animation/Walk`, by its name — what a clip is
//! named by when it is inside a model rather than a `.anim.ron`.

use std::fmt;

use crate::path::AssetPath;

/// Which of a model's animations a sub-asset path names.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum AnimationLabel {
    /// The file's animation at this index: `Animation0`, Bevy's label.
    Index(usize),
    /// The file's first animation of this name: `Animation/Walk`. Survives
    /// a re-export that reorders the animations.
    Name(String),
}

const PREFIX: &str = "Animation";

impl fmt::Display for AnimationLabel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Index(n) => write!(f, "{PREFIX}{n}"),
            Self::Name(name) => write!(f, "{PREFIX}/{name}"),
        }
    }
}

impl AnimationLabel {
    /// The sub-asset path of this animation of the model at `file`, if it
    /// can be spelled as one: a name an asset path would change (a `:`,
    /// a doubled or trailing `/`, a `..` part) cannot, and is reached by
    /// its index instead ([`of`](Self::of) chooses).
    pub fn path(&self, file: &AssetPath) -> Option<AssetPath> {
        let path = AssetPath::new(&format!("{}#{self}", file.as_str())).ok()?;
        (Self::split(&path).as_ref() == Some(&(file.clone(), self.clone()))).then_some(path)
    }

    /// The label `text` spells, if it spells one.
    pub fn parse(text: &str) -> Option<Self> {
        let rest = text.strip_prefix(PREFIX)?;
        if let Some(name) = rest.strip_prefix('/') {
            return (!name.is_empty()).then(|| Self::Name(name.to_owned()));
        }
        if rest.is_empty() || !rest.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        rest.parse().ok().map(Self::Index)
    }

    /// The model file and label of an animation's path, when it is one:
    /// `models/hero.glb#Animation/Walk` → (`models/hero.glb`, `Walk`).
    /// Split at the first `#` that ends a model file's name, so a name
    /// holding `#` is still read whole (and a file whose own name holds
    /// one still splits right).
    pub fn split(path: &AssetPath) -> Option<(AssetPath, Self)> {
        let text = path.as_str();
        for (at, _) in text.match_indices('#') {
            let (file, label) = (&text[..at], &text[at + 1..]);
            if !crate::watch::is_model(file) {
                continue;
            }
            // A `#` inside a folder's name (`a.glb#x/hero.glb#…`) ends a
            // model's name too, but no label follows it: try the next.
            let Some(label) = Self::parse(label) else {
                continue;
            };
            let Ok(file) = AssetPath::new(file) else {
                continue;
            };
            return Some((file, label));
        }
        None
    }

    /// Whether `path` names a model's animation.
    pub fn is_animation(path: &AssetPath) -> bool {
        Self::split(path).is_some()
    }

    /// The path a clip names the animation at `index` of the model at
    /// `file` by, whose animations are named `names`: by its name when it
    /// has one no earlier animation shares and a path can spell, else by
    /// its index.
    pub fn of(file: &AssetPath, index: usize, names: &[Option<String>]) -> AssetPath {
        let by_name = names.get(index).and_then(Option::as_deref).filter(|name| {
            !name.is_empty()
                && names[..index]
                    .iter()
                    .all(|other| other.as_deref() != Some(*name))
        });
        by_name
            .and_then(|name| Self::Name(name.to_owned()).path(file))
            .unwrap_or_else(|| {
                Self::Index(index)
                    .path(file)
                    .expect("a model's path with `#Animation` and digits appended is valid")
            })
    }

    /// The animation of `names` this label names: its index — the first
    /// of its name for a name. `None` when the file has none such.
    pub fn find(&self, names: &[Option<String>]) -> Option<usize> {
        match self {
            Self::Index(n) => (*n < names.len()).then_some(*n),
            Self::Name(name) => names
                .iter()
                .position(|other| other.as_deref() == Some(name.as_str())),
        }
    }

    /// What the import settings call the animation at `index` named
    /// `name`: its name, or `Animation{index}` for one without.
    pub fn setting_name(index: usize, name: Option<&str>) -> String {
        match name.filter(|n| !n.is_empty()) {
            Some(name) => name.to_owned(),
            None => Self::Index(index).to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(raw: &str) -> AssetPath {
        AssetPath::new(raw).expect("a path")
    }

    #[test]
    fn an_animation_is_named_by_index_or_by_name() {
        let file = path("models/hero.glb");
        let names = vec![
            Some("Walk".to_owned()),
            None,
            Some("Walk".to_owned()),
            Some("a#b".to_owned()),
            Some("bad//name".to_owned()),
            Some("C:/x".to_owned()),
        ];
        let labels: Vec<String> = (0..names.len())
            .map(|i| AnimationLabel::of(&file, i, &names).as_str().to_owned())
            .collect();
        assert_eq!(
            labels,
            [
                "models/hero.glb#Animation/Walk",
                "models/hero.glb#Animation1",
                "models/hero.glb#Animation2",
                "models/hero.glb#Animation/a#b",
                "models/hero.glb#Animation4",
                "models/hero.glb#Animation5",
            ]
        );
        for (i, label) in labels.iter().enumerate() {
            let (model, label) = AnimationLabel::split(&path(label)).expect("splits");
            assert_eq!(model, file);
            assert_eq!(label.find(&names), Some(if i == 2 { 2 } else { i }));
        }
        assert_eq!(AnimationLabel::Name("Run".into()).find(&names), None);
        assert_eq!(AnimationLabel::Index(9).find(&names), None);
        assert_eq!(AnimationLabel::setting_name(1, None), "Animation1");
        assert_eq!(AnimationLabel::setting_name(0, Some("Walk")), "Walk");
    }

    #[test]
    fn what_is_not_an_animation_does_not_split() {
        for raw in [
            "models/hero.glb",
            "models/hero.glb#Animation",
            "models/hero.glb#Animation/",
            "models/hero.glb#Animation+1",
            "models/hero.glb#Mesh0/Primitive0",
            "walk.anim.ron",
            "textures/a.png#Animation0",
        ] {
            assert!(!AnimationLabel::is_animation(&path(raw)), "{raw}");
        }
        assert_eq!(
            AnimationLabel::split(&path("models/a#b.gltf#Animation3")),
            Some((path("models/a#b.gltf"), AnimationLabel::Index(3)))
        );
        assert_eq!(
            AnimationLabel::split(&path("models/a.glb#x/hero.glb#Animation0")),
            Some((path("models/a.glb#x/hero.glb"), AnimationLabel::Index(0))),
            "a folder named like a model's sub-asset is passed over"
        );
    }
}
