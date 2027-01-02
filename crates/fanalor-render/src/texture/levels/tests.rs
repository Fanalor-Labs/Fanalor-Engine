use super::*;

fn picture(width: u32, height: u32, texel: impl Fn(u32, u32) -> [u8; 4]) -> DecodedImage {
    let rgba = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .flat_map(|(x, y)| texel(x, y))
        .collect();
    DecodedImage {
        rgba,
        width,
        height,
    }
}

fn texels(level: &DecodedImage) -> &[[u8; 4]] {
    level.rgba.as_chunks::<4>().0
}

/// Half black and half white is half the light: 188 as sRGB stores it, and
/// 128 only where the numbers are not light.
#[test]
fn a_checker_averages_to_half_the_light_of_a_colour_and_half_the_number_of_data() {
    let checker = picture(64, 64, |x, y| {
        let c = if (x + y) % 2 == 0 { 255 } else { 0 };
        [c, c, c, 255]
    });
    for (read_as, grey) in [
        (TextureUse::Color, 188),
        (TextureUse::Translucent, 188),
        (TextureUse::cut_out(0.5), 188),
        (TextureUse::Data, 128),
    ] {
        let levels = mip_levels(&checker, read_as);
        assert_eq!(levels.len(), 6, "32 down to 1");
        for level in &levels {
            assert!(
                texels(level).iter().all(|t| *t == [grey, grey, grey, 255]),
                "{read_as:?} at {}: {:?}",
                level.width,
                texels(level)[0]
            );
        }
    }
}

#[test]
fn sides_halve_rounded_down_to_one_texel_and_no_size_is_refused() {
    let sizes = |width, height| -> Vec<(u32, u32)> {
        let flat = picture(width, height, |_, _| [200, 100, 50, 255]);
        mip_levels(&flat, TextureUse::Color)
            .iter()
            .map(|level| {
                assert!(texels(level).iter().all(|t| *t == [200, 100, 50, 255]));
                assert_eq!(texels(level).len() as u32, level.width * level.height);
                (level.width, level.height)
            })
            .collect()
    };
    assert_eq!(sizes(8, 2), [(4, 1), (2, 1), (1, 1)]);
    assert_eq!(sizes(7, 5), [(3, 2), (1, 1)]);
    assert_eq!(sizes(1, 6), [(1, 3), (1, 1)]);
    assert_eq!(sizes(1, 1), []);
    assert_eq!(sizes(300, 1).len(), 8);
    // What the upload refuses has no levels, rather than a panic.
    let short = DecodedImage {
        rgba: vec![0; 12],
        width: 2,
        height: 2,
    };
    assert!(mip_levels(&short, TextureUse::Color).is_empty());
    assert!(mip_levels(&picture(0, 4, |_, _| [0; 4]), TextureUse::Data).is_empty());
}

/// Every texel of an odd side weighs the same in the end: the one texel
/// left is the mean of the whole picture, wherever a bright one lies.
#[test]
fn a_picture_with_an_odd_side_averages_evenly() {
    for at in 0..5 {
        let one = picture(5, 1, |x, _| if x == at { [255; 4] } else { [0, 0, 0, 255] });
        let first = &mip_levels(&one, TextureUse::Data)[0];
        let sum: u32 = texels(first).iter().map(|t| u32::from(t[0])).sum();
        assert_eq!(first.width, 2);
        assert!(sum.abs_diff(102) <= 1, "{at}: {sum}, 255 over 2.5 texels");
    }
}

/// Green leaves with black under the gaps, as image editors save them: seen
/// through its alpha the picture is green at every level; drawn opaque, where
/// the black shows, it darkens as what is shown does.
#[test]
fn colour_nobody_sees_does_not_stain_what_is_seen() {
    let leaves = picture(16, 16, |x, _| {
        if x % 2 == 0 {
            [0, 200, 0, 255]
        } else {
            [0, 0, 0, 0]
        }
    });
    for level in mip_levels(&leaves, TextureUse::Translucent) {
        assert!(
            texels(&level).iter().all(|t| *t == [0, 200, 0, 128]),
            "{:?}",
            texels(&level)[0]
        );
    }
    let opaque = &mip_levels(&leaves, TextureUse::Color)[0];
    assert_eq!(texels(opaque)[0][0], 0);
    assert!((140..150).contains(&texels(opaque)[0][1]), "half the light");
    // Where nothing is seen the colour under it stays, for the sampler
    // blends it into the edge beside it.
    let hidden = picture(4, 4, |_, _| [90, 160, 30, 0]);
    for level in mip_levels(&hidden, TextureUse::Translucent) {
        assert!(texels(&level).iter().all(|t| *t == [90, 160, 30, 0]));
    }
}

#[test]
fn a_normal_map_stays_unit_and_keeps_its_mean_direction() {
    // Left and right by turns, 45 degrees each way: straight out between.
    let bumps = picture(32, 32, |x, _| {
        let side = if x % 2 == 0 { 218 } else { 37 };
        [side, 128, 218, 255]
    });
    for level in mip_levels(&bumps, TextureUse::Normal) {
        for t in texels(&level) {
            assert!(t[0].abs_diff(128) <= 1 && t[1].abs_diff(128) <= 1, "{t:?}");
            assert!(t[2] >= 254, "straight out and of length 1: {t:?}");
        }
    }
    // Noise of every direction out of the surface.
    let mut noise = Noise(7);
    let rough: Vec<[u8; 4]> = (0..64 * 64)
        .map(|_| {
            let (x, y) = (noise.unit() * 1.4 - 0.7, noise.unit() * 1.4 - 0.7);
            let z = (1.0 - x * x - y * y).max(0.0).sqrt();
            let stored = |n: f32| ((n * 0.5 + 0.5) * 255.0).round() as u8;
            [stored(x), stored(y), stored(z), 255]
        })
        .collect();
    let rough = picture(64, 64, |x, y| rough[(y * 64 + x) as usize]);
    for level in mip_levels(&rough, TextureUse::Normal) {
        for t in texels(&level) {
            let v = [t[0], t[1], t[2]].map(|c| f32::from(c) / 255.0 * 2.0 - 1.0);
            let length = v.iter().map(|n| n * n).sum::<f32>().sqrt();
            assert!((length - 1.0).abs() < 0.01, "{t:?}: {length}");
        }
    }
    // Vectors that cancel out have no direction: straight out.
    let opposite = picture(2, 1, |x, _| {
        if x == 0 {
            [255, 128, 128, 255]
        } else {
            [0, 127, 127, 255]
        }
    });
    assert_eq!(
        mip_levels(&opposite, TextureUse::Normal)[0].rgba,
        [128, 128, 255, 255]
    );
}

/// A cheap generator, the same numbers every run.
struct Noise(u32);

impl Noise {
    fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }
}

/// Blades of grass: thin, slanted, soft at their edges, some of the height
/// each.
fn grass(size: u32) -> DecodedImage {
    let mut noise = Noise(99);
    let blades: Vec<[f32; 4]> = (0..size / 8)
        .map(|_| {
            [
                noise.unit(),
                noise.unit() * 0.3 - 0.15,
                0.3 + 0.7 * noise.unit(),
                0.004 + 0.008 * noise.unit(),
            ]
        })
        .collect();
    picture(size, size, |x, y| {
        let (u, v) = (x as f32 / size as f32, 1.0 - y as f32 / size as f32);
        let alpha = blades
            .iter()
            .map(|&[at, lean, height, half]| {
                let wide = half * (1.0 - v / height).max(0.0);
                let off = (u - at - lean * v).abs();
                ((wide - off) * size as f32 + 0.5).clamp(0.0, 1.0)
            })
            .fold(0.0, f32::max);
        [60, 140, 40, (alpha * 255.0).round() as u8]
    })
}

/// Round leaves over half the picture.
fn leaves(size: u32) -> DecodedImage {
    let mut noise = Noise(3);
    let spots: Vec<[f32; 3]> = (0..120)
        .map(|_| [noise.unit(), noise.unit(), 0.02 + 0.03 * noise.unit()])
        .collect();
    picture(size, size, |x, y| {
        let (u, v) = (x as f32 / size as f32, y as f32 / size as f32);
        let alpha = spots
            .iter()
            .map(|&[a, b, r]| ((r - (u - a).hypot(v - b)) * size as f32 + 0.5).clamp(0.0, 1.0))
            .fold(0.0, f32::max);
        [60, 140, 40, (alpha * 255.0).round() as u8]
    })
}

fn covered(image: &DecodedImage, least: u8) -> f64 {
    let passing = texels(image).iter().filter(|t| t[3] >= least).count();
    passing as f64 / texels(image).len() as f64
}

/// The stage's figure: within 2 % at every level of 8 by 8 or more.
#[test]
fn a_cut_out_covers_as_much_at_every_level_as_the_picture() {
    for (name, image) in [
        ("grass", grass(512)),
        ("leaves", leaves(512)),
        ("leaves, odd", leaves(365)),
    ] {
        for cutoff in [0.3, 0.5, 0.8] {
            let read_as = TextureUse::cut_out(cutoff);
            let TextureUse::CutOut { least } = read_as else {
                unreachable!("a cut-out");
            };
            let whole = covered(&image, least);
            let plain = mip_levels(&image, TextureUse::Translucent);
            let mut worst = (0.0f64, 0);
            let mut worst_plain = 0.0f64;
            for (level, plain) in mip_levels(&image, read_as).iter().zip(&plain) {
                if level.width.min(level.height) < 8 {
                    break;
                }
                let off = (covered(level, least) - whole).abs();
                if off > worst.0 {
                    worst = (off, level.width);
                }
                worst_plain = worst_plain.max((covered(plain, least) - whole).abs());
            }
            println!(
                "{name} at {cutoff}: covers {:.1} %, off by {:.2} % at worst (at {}), {:.1} % unscaled",
                whole * 100.0,
                worst.0 * 100.0,
                worst.1,
                worst_plain * 100.0
            );
            assert!(worst.0 <= 0.02, "{name} at {cutoff}: {worst:?} of {whole}");
        }
    }
}

#[test]
fn a_cut_out_that_hides_all_or_nothing_goes_on_doing_so() {
    let faint = picture(16, 16, |_, _| [10, 20, 30, 100]);
    let levels = mip_levels(&faint, TextureUse::cut_out(0.5));
    assert!(levels.iter().all(|l| covered(l, 128) == 0.0));
    let levels = mip_levels(&faint, TextureUse::cut_out(0.2));
    assert!(levels.iter().all(|l| covered(l, 51) == 1.0));
    assert_eq!(texels(&levels[0])[0], [10, 20, 30, 100], "left as it is");
    let empty = picture(16, 16, |_, _| [10, 20, 30, 0]);
    for cutoff in [0.0, 0.5] {
        let levels = mip_levels(&empty, TextureUse::cut_out(cutoff));
        assert!(levels.iter().all(|l| texels(l).iter().all(|t| t[3] == 0)));
    }
}

#[test]
fn a_cutoff_becomes_the_least_alpha_that_passes_it() {
    for byte in 0..=255u8 {
        let cutoff = f32::from(byte) / 255.0;
        assert_eq!(
            TextureUse::cut_out(cutoff),
            TextureUse::CutOut { least: byte }
        );
    }
    assert_eq!(TextureUse::cut_out(0.5), TextureUse::CutOut { least: 128 });
    assert_eq!(TextureUse::cut_out(0.2), TextureUse::CutOut { least: 51 });
    assert_eq!(TextureUse::cut_out(7.0), TextureUse::CutOut { least: 255 });
    assert_eq!(
        TextureUse::cut_out(f32::NAN),
        TextureUse::CutOut { least: 0 }
    );
}

#[test]
fn uses_that_come_to_the_same_on_a_picture_share_their_levels() {
    let colours = [
        TextureUse::Color,
        TextureUse::Translucent,
        TextureUse::cut_out(0.5),
        TextureUse::cut_out(0.3),
    ];
    let wall = picture(4, 4, |x, y| [(x * 60) as u8, (y * 60) as u8, 0, 255]);
    let made = TextureLevels::of_each(&wall, &colours);
    assert_eq!(
        made.len(),
        1,
        "an opaque picture has one way of being a colour"
    );
    assert!(colours.iter().all(|&read_as| made[0].serves(read_as)));
    assert!(!made[0].serves(TextureUse::Data) && !made[0].serves(TextureUse::Normal));
    assert_eq!(made[0].levels(), mip_levels(&wall, TextureUse::Color));

    let fence = picture(4, 4, |x, _| [9, 9, 9, (x * 80) as u8]);
    let both = [colours[2], colours[3], colours[2], TextureUse::Data];
    let made = TextureLevels::of_each(&fence, &both);
    let uses: Vec<TextureUse> = made.iter().map(TextureLevels::read_as).collect();
    assert_eq!(uses, [colours[2], colours[3], TextureUse::Data]);
    assert!(!made[0].serves(colours[3]) && !made[0].serves(TextureUse::Color));
}
