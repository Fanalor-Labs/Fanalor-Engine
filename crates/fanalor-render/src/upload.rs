//! A buffer made with its contents: created unmapped, then written through
//! the queue.
//!
//! `wgpu::util::DeviceExt::create_buffer_init` maps the buffer at creation
//! and copies into the mapped range. Once the device is lost that panics:
//! on the web the browser's `createBuffer` throws on a mapped buffer and
//! wgpu unwraps it; natively the mapped range is refused and wgpu
//! `expect`s it. `Queue::write_buffer` into an unmapped buffer does not:
//! on a lost device WebGPU makes it a no-op, and wgpu-core answers it with
//! a device-lost error that wgpu drops rather than hands to the error
//! handler. So every buffer the engine makes with contents goes through
//! [`upload_buffer`], and `clippy.toml` disallows the old method (stage
//! 165; what its tests cover is in the decision).
//!
//! The write lands before the next submission's commands, which is where
//! every buffer made here is first read.

/// A buffer of `desc.usage` holding `desc.contents`, never mapped.
///
/// `COPY_DST` is added to the usage, as the write needs it. Empty contents
/// make an empty buffer and write nothing, as `create_buffer_init` did.
/// Contents of a length that is no multiple of
/// [`wgpu::COPY_BUFFER_ALIGNMENT`] are padded with zeros to the next one:
/// the buffer's size and the write's both must be.
pub fn upload_buffer(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    desc: &wgpu::util::BufferInitDescriptor<'_>,
) -> wgpu::Buffer {
    let contents = desc.contents;
    let align = wgpu::COPY_BUFFER_ALIGNMENT as usize;
    let size = contents.len().next_multiple_of(align);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: desc.label,
        size: size as u64,
        usage: desc.usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    if contents.is_empty() {
        return buffer;
    }
    if size == contents.len() {
        queue.write_buffer(&buffer, 0, contents);
    } else {
        let mut padded = Vec::with_capacity(size);
        padded.extend_from_slice(contents);
        padded.resize(size, 0);
        queue.write_buffer(&buffer, 0, &padded);
    }
    buffer
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bytes `buffer` holds once the queue's writes have landed.
    fn read(gpu: &crate::GpuContext, buffer: &wgpu::Buffer) -> Vec<u8> {
        let (device, queue) = (gpu.device(), gpu.queue());
        let staging = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("upload-test-staging"),
            size: buffer.size(),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_buffer_to_buffer(buffer, 0, &staging, 0, buffer.size());
        queue.submit([encoder.finish()]);
        staging.map_async(wgpu::MapMode::Read, .., |result| {
            result.expect("a live device maps its staging buffer");
        });
        gpu.poll(wgpu::PollType::wait_indefinitely())
            .expect("a live device finishes its copy");
        let bytes = staging
            .get_mapped_range(..)
            .expect("a mapped buffer's range reads")
            .to_vec();
        staging.unmap();
        bytes
    }

    #[test]
    fn contents_land_padded_to_a_word_and_empty_writes_nothing() {
        let Some(gpu) = crate::GpuContext::headless(4, 4) else {
            eprintln!("no adapter: skipping");
            return;
        };
        let (device, queue) = (gpu.device(), gpu.queue());
        let odd = upload_buffer(
            device,
            queue,
            &wgpu::util::BufferInitDescriptor {
                label: Some("odd"),
                contents: &[1, 2, 3, 4, 5],
                usage: wgpu::BufferUsages::COPY_SRC,
            },
        );
        assert_eq!(odd.size(), 8, "5 bytes padded to 2 words");
        assert!(odd.usage().contains(wgpu::BufferUsages::COPY_DST));
        assert_eq!(read(&gpu, &odd), [1, 2, 3, 4, 5, 0, 0, 0]);

        let empty = upload_buffer(
            device,
            queue,
            &wgpu::util::BufferInitDescriptor {
                label: Some("empty"),
                contents: &[],
                usage: wgpu::BufferUsages::VERTEX,
            },
        );
        assert_eq!(empty.size(), 0);
        assert_eq!(gpu.uncaptured_errors(), 0, "neither is an error");
    }
}
