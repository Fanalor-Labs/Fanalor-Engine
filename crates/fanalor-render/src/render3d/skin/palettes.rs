//! A frame's joint palettes on the GPU: every skin's in one uniform
//! buffer, each bound at its own offset.

use super::palette::{JointPalette3D, PALETTE_BYTES};

/// The palettes of one frame's skins, uploaded together: each at an offset
/// of one buffer aligned to the device's uniform offset alignment, bound
/// as group 2 with that offset — [`PALETTE_BYTES`] from there, so a short
/// palette's window reaches into the next one's, which its vertices never
/// read (the draw list pads a palette to the joints its mesh names).
///
/// One buffer and one bind group, grown and never shrunk, rather than a
/// group per skin: a frame of fifty characters is one write. Kept by a
/// pass from frame to frame; the main pass's is read by its shadow pass
/// too, so a frame's palettes go up once.
#[derive(Debug)]
pub struct JointPalettes3D {
    label: &'static str,
    buffer: Option<wgpu::Buffer>,
    group: Option<wgpu::BindGroup>,
    /// Each palette's offset this frame.
    offsets: Vec<u32>,
    /// What is written: the palettes at their offsets. Kept for its
    /// storage.
    staging: Vec<u8>,
}

impl JointPalettes3D {
    /// None yet; its buffer is named `label`.
    pub fn new(label: &'static str) -> Self {
        Self {
            label,
            buffer: None,
            group: None,
            offsets: Vec::new(),
            staging: Vec::new(),
        }
    }

    /// Writes `palettes` for this frame's draws, bound against `layout`
    /// ([`SurfaceLayouts::skin`](crate::render3d::SurfaceLayouts::skin)).
    /// The buffer is made again, larger, when they do not fit — its group
    /// with it. Lands at the next submit, as every buffer write does.
    pub fn upload(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
        palettes: &[JointPalette3D],
    ) {
        self.offsets.clear();
        self.staging.clear();
        if palettes.is_empty() {
            return;
        }
        let align = u64::from(device.limits().min_uniform_buffer_offset_alignment.max(1));
        let mut at = 0u64;
        for palette in palettes {
            let Ok(offset) = u32::try_from(at) else {
                log::error!("joint palettes past 4 GiB; the rest are not drawn skinned");
                break;
            };
            self.offsets.push(offset);
            let bytes = palette.bytes();
            self.staging.resize(at as usize, 0);
            self.staging.extend_from_slice(bytes);
            at = (at + bytes.len() as u64).div_ceil(align) * align;
        }
        let last = u64::from(*self.offsets.last().expect("one pushed at least"));
        let needed = last + PALETTE_BYTES;
        let fits = self.buffer.as_ref().is_some_and(|b| b.size() >= needed);
        if !fits {
            let size = needed.next_power_of_two().max(PALETTE_BYTES * 4);
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(self.label),
                size,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.group = Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(self.label),
                layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &buffer,
                        offset: 0,
                        size: wgpu::BufferSize::new(PALETTE_BYTES),
                    }),
                }],
            }));
            self.buffer = Some(buffer);
        }
        // Whole words: a palette is whole matrices, so it already is.
        self.staging
            .resize(self.staging.len().next_multiple_of(4), 0);
        if let Some(buffer) = &self.buffer {
            queue.write_buffer(buffer, 0, &self.staging);
        }
    }

    /// How many palettes this frame has.
    pub fn len(&self) -> usize {
        self.offsets.len()
    }

    /// Whether this frame has none.
    pub fn is_empty(&self) -> bool {
        self.offsets.is_empty()
    }

    /// Palette `index`'s offset, if this frame has it.
    pub fn offset(&self, index: u32) -> Option<u32> {
        self.offsets.get(index as usize).copied()
    }

    /// Binds palette `index` as group 2 of `pass`; whether this frame has
    /// it (a draw naming one it has not is the draw list's bug, said by the
    /// caller).
    pub fn bind(&self, pass: &mut wgpu::RenderPass<'_>, index: u32) -> bool {
        match (&self.group, self.offset(index)) {
            (Some(group), Some(offset)) => {
                pass.set_bind_group(2, group, &[offset]);
                true
            }
            _ => false,
        }
    }
}
