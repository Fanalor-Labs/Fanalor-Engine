//! Images encoded in memory, for a fixture that embeds one.

/// The bytes of a PNG of `width` x `height` in one flat colour.
pub fn png_bytes(width: u32, height: u32, rgba: [u8; 4]) -> Vec<u8> {
    use image::ImageEncoder;

    let pixels: Vec<u8> = (0..width * height).flat_map(|_| rgba).collect();
    let mut out = Vec::new();
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(&pixels, width, height, image::ExtendedColorType::Rgba8)
        .expect("encoding the test PNG");
    out
}

/// The bytes of a JPEG of `width` x `height` in one flat colour, at the
/// highest quality.
pub fn jpeg_bytes(width: u32, height: u32, rgb: [u8; 3]) -> Vec<u8> {
    use image::ImageEncoder;

    let pixels: Vec<u8> = (0..width * height).flat_map(|_| rgb).collect();
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 100)
        .write_image(&pixels, width, height, image::ExtendedColorType::Rgb8)
        .expect("encoding the test JPEG");
    out
}

/// The bytes of a PNG of `width` x `height` whose pixel at `(x, y)` — from
/// the top left — is `pixel(x, y)`.
pub fn png_bytes_with(width: u32, height: u32, pixel: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
    use image::ImageEncoder;

    let pixels: Vec<u8> = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .flat_map(|(x, y)| pixel(x, y))
        .collect();
    let mut out = Vec::new();
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(&pixels, width, height, image::ExtendedColorType::Rgba8)
        .expect("encoding the test PNG");
    out
}

/// A `side` x `side` white ring on transparent: opaque where a texel's
/// centre is between `inner` and `outer` texels from the image's middle —
/// a cut-out with a hole in it.
pub fn ring_png(side: u32, inner: f32, outer: f32) -> Vec<u8> {
    let middle = side as f32 * 0.5;
    png_bytes_with(side, side, |x, y| {
        let (dx, dy) = (x as f32 + 0.5 - middle, y as f32 + 0.5 - middle);
        let r = (dx * dx + dy * dy).sqrt();
        if (inner..=outer).contains(&r) {
            [255, 255, 255, 255]
        } else {
            [255, 255, 255, 0]
        }
    })
}
