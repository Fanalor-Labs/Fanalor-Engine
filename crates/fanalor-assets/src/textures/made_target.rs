//! Textures the engine draws into with no file behind them — a UI panel's
//! (stage 179a) — kept under a handle surfaces sample them through.

use fanalor_render::wgpu::Device;
use fanalor_render::{Filter, RenderTarget, Texture};

use super::Textures;
use crate::handle::Handle;

impl Textures {
    /// Makes a target of `width` × `height` pixels in the format render
    /// textures are made in, and a handle sprites and surfaces show it
    /// through. No file stands behind it: [`reload`](Self::reload) never
    /// touches it, [`loaded`](Self::loaded) does not list it, and a lost
    /// device makes it again empty, at its size, for its owner to draw.
    /// Filtered linearly, as a picture seen at an angle is.
    pub fn insert_target(
        &mut self,
        device: &Device,
        label: &str,
        width: u32,
        height: u32,
    ) -> Handle<Texture> {
        let target = self.make_target(device, label, width, height);
        let handle = self.insert(device, Texture::of_target(device, &target, Filter::Linear));
        self.made_targets.insert(handle, target);
        handle
    }

    /// Makes `handle`'s target again at `width` × `height`, empty, under
    /// the same handle; whether it was one [`insert_target`] made and its
    /// size changed. What showed the old one shows the new one from the
    /// next bind.
    ///
    /// [`insert_target`]: Self::insert_target
    pub fn resize_target(
        &mut self,
        device: &Device,
        handle: Handle<Texture>,
        width: u32,
        height: u32,
    ) -> bool {
        let Some(target) = self.made_targets.get(&handle) else {
            return false;
        };
        if (target.width(), target.height()) == (width.max(1), height.max(1)) {
            return false;
        }
        let label = format!("made-target-{}", handle.index());
        let target = self.make_target(device, &label, width, height);
        self.swap(
            device,
            handle,
            Texture::of_target(device, &target, Filter::Linear),
        );
        self.made_targets.insert(handle, target);
        true
    }

    /// The target `handle` draws into, when [`insert_target`] made it.
    ///
    /// [`insert_target`]: Self::insert_target
    pub fn made_target(&self, handle: Handle<Texture>) -> Option<&RenderTarget> {
        self.made_targets.get(&handle)
    }

    fn make_target(&self, device: &Device, label: &str, width: u32, height: u32) -> RenderTarget {
        RenderTarget::new(
            device,
            label,
            self.target_format,
            width,
            height,
            Filter::Linear,
        )
    }

    /// Makes every engine-made target again on `device`, at its size and
    /// empty: part of [`recreate`](Self::recreate).
    pub(super) fn recreate_made_targets(&mut self, device: &Device) {
        let sizes: Vec<(Handle<Texture>, u32, u32)> = self
            .made_targets
            .iter()
            .map(|(&handle, target)| (handle, target.width(), target.height()))
            .collect();
        for (handle, width, height) in sizes {
            let label = format!("made-target-{}", handle.index());
            let target = self.make_target(device, &label, width, height);
            self.swap(
                device,
                handle,
                Texture::of_target(device, &target, Filter::Linear),
            );
            self.made_targets.insert(handle, target);
        }
    }
}
