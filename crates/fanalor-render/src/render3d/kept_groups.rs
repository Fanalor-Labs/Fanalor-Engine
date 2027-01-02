//! Bind groups kept by what they bind, so shots that take turns on two
//! skies or two sizes swap groups instead of making one each.

/// How many uses ago a group was last asked for when it is let go: a frame's
/// shots each ask for two or three, so a few shots' all stay.
const KEPT_USES: u64 = 16;

/// Groups by `K`, each let go once it has gone [`KEPT_USES`] others unasked
/// for: what it binds may be gone, a sky or a size of window no longer drawn.
#[derive(Debug)]
pub(super) struct KeptGroups<K> {
    kept: Vec<(K, wgpu::BindGroup, u64)>,
    uses: u64,
}

impl<K: PartialEq> KeptGroups<K> {
    /// None yet.
    pub fn new() -> Self {
        Self {
            kept: Vec::new(),
            uses: 0,
        }
    }

    /// Lets go of all of them: something every one binds is another now.
    pub fn clear(&mut self) {
        self.kept.clear();
    }

    /// The group of `key`, made by `make` the first time.
    pub fn get(&mut self, key: K, make: impl FnOnce() -> wgpu::BindGroup) -> wgpu::BindGroup {
        self.uses += 1;
        let now = self.uses;
        self.kept.retain(|(_, _, used)| used + KEPT_USES >= now);
        if let Some((_, group, used)) = self.kept.iter_mut().find(|(k, ..)| *k == key) {
            *used = now;
            return group.clone();
        }
        let group = make();
        self.kept.push((key, group.clone(), now));
        group
    }
}
