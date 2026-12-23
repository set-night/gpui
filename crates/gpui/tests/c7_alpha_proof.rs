use gpui::{BgraImage, swap_rgba_pa_to_bgra};

fn reference(channel: u8, alpha: u8) -> u8 {
    if alpha == 0 || alpha == 255 {
        return channel;
    }
    let numerator = u32::from(channel) * 255;
    let denominator = u32::from(alpha);
    let quotient = numerator / denominator;
    let remainder = numerator % denominator;
    (quotient + u32::from(remainder * 2 >= denominator)).min(255) as u8
}

fn input(channel: u8, alpha: u8) -> [u8; 4] {
    [channel, channel ^ 0xa5, channel.rotate_left(3), alpha]
}

fn expected([b, g, r, alpha]: [u8; 4]) -> [u8; 4] {
    [
        reference(b, alpha),
        reference(g, alpha),
        reference(r, alpha),
        alpha,
    ]
}

#[test]
fn table_scalar_and_rgba_swap_match_the_byte_oracle() {
    let source = (0..=255u8)
        .flat_map(|alpha| (0..=255u8).map(move |channel| input(channel, alpha)))
        .collect::<Vec<_>>();
    let mut table_input = Vec::with_capacity(source.len() * 8);
    for pixel in source.chunks_exact(8) {
        for rgba in pixel {
            table_input.extend_from_slice(rgba);
            table_input.extend_from_slice(&[37, 71, 193, rgba[3].wrapping_add(1)]);
        }
    }
    let table = BgraImage::from_premultiplied_bgra(512, 256, table_input).unwrap();
    let mut mismatched_pairs = 0;
    let mut first = None;
    let mut roundtrips = 0;

    for (index, original) in source.into_iter().enumerate() {
        let [b, g, r, alpha] = original;
        let scalar = BgraImage::from_premultiplied_bgra(1, 1, original.to_vec()).unwrap();
        let mut rgba = [r, g, b, alpha];
        swap_rgba_pa_to_bgra(&mut rgba);
        assert_eq!(
            table.pixels()[index * 2],
            scalar.pixels()[0],
            "{original:?}"
        );
        assert_eq!(
            table.pixels()[index * 2 + 1],
            BgraImage::from_premultiplied_bgra(1, 1, vec![37, 71, 193, alpha.wrapping_add(1)])
                .unwrap()
                .pixels()[0],
            "mixed-block neighbor {index}"
        );
        assert_eq!(scalar.pixels()[0], rgba, "{original:?}");
        let oracle = expected(original);
        if rgba[0] != oracle[0] {
            mismatched_pairs += 1;
            first.get_or_insert((b, alpha, rgba[0], oracle[0]));
        }
        if (1..255).contains(&alpha) && b <= alpha {
            let recovered = (u32::from(rgba[0]) * u32::from(alpha) + 127) / 255;
            assert_eq!(recovered, u32::from(b), "{original:?}");
            roundtrips += 1;
        }
    }
    assert_eq!(roundtrips, 32_639);
    println!(
        "65,536 byte pairs, 196,608 table/scalar/swizzle channel comparisons; {roundtrips} valid partial-alpha round trips"
    );
    assert_eq!(
        mismatched_pairs, 0,
        "first (channel, alpha, actual, expected) = {first:?}"
    );
}

#[test]
fn alpha_endpoints_and_every_block_tail_preserve_the_pixel_contract() {
    for alpha in [0, 255] {
        let bytes = (0..32).flat_map(|i| input(i, alpha)).collect::<Vec<_>>();
        let image = BgraImage::from_premultiplied_bgra(32, 1, bytes.clone()).unwrap();
        assert_eq!(image.as_bytes(), bytes);
    }

    for len in 1..=47u32 {
        let pixels = (0..len)
            .map(|i| match i % 5 {
                0 => [1, 0, 2, 2],
                1 => [13, 16, 19, 0],
                2 => [41, 131, 241, 255],
                3 => [78, 15, 19, 36],
                _ => [7, 29, 190, 211],
            })
            .collect::<Vec<_>>();
        let bytes = pixels.iter().copied().flatten().collect::<Vec<_>>();
        let pointer = bytes.as_ptr();
        let image = BgraImage::from_premultiplied_bgra(len, 1, bytes).unwrap();
        assert_eq!(
            image.pixels(),
            pixels.iter().copied().map(expected).collect::<Vec<_>>(),
            "length {len}"
        );
        assert!(!image.is_premultiplied());
        assert_eq!(image.into_bytes().as_ptr(), pointer);
    }
    println!(
        "Uniform alpha endpoints and lengths 1–47: every tail length, straight-alpha flag and buffer reuse"
    );
}
