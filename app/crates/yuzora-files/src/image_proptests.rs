//! Properties of what the image viewer reads from an image's header: what the
//! fixes to it restored, over generated GIFs, WebPs and bytes.

use super::*;
use proptest::prelude::*;

fn config(cases: u32) -> ProptestConfig {
    ProptestConfig {
        cases,
        failure_persistence: None,
        ..ProptestConfig::default()
    }
}

/// A WebP's RIFF container: its chunks, each its size and its padding.
fn webp(chunks: &[(&[u8; 4], u32)]) -> Vec<u8> {
    let mut b = b"RIFF\0\0\0\0WEBP".to_vec();
    for (fourcc, size) in chunks {
        b.extend(*fourcc);
        b.extend(size.to_le_bytes());
        b.extend(std::iter::repeat_n(0u8, (*size + (*size & 1)) as usize));
    }
    b
}

proptest! {
    #![proptest_config(config(256))]

    /// 8ae9713f: a GIF counts as many frames as it holds; cut short, it counts
    /// no more than are there; and no bytes make the count panic.
    #[test]
    fn a_gif_counts_the_frames_it_holds_and_no_more_when_cut_short(
        size in 1u16..64,
        frames in 0usize..8,
        cut in any::<prop::sample::Index>(),
        noise in prop::collection::vec(any::<u8>(), 0..64),
    ) {
        let gif = test_gif(size, frames);
        prop_assert_eq!(gif_frames(&gif), frames as u64);
        prop_assert!(gif_frames(&gif[..cut.index(gif.len() + 1)]) <= frames as u64);
        let _ = gif_frames(&noise);
    }

    /// 8ae9713f: a WebP's frames are its `ANMF` chunks (one when still),
    /// whatever sizes its chunks claim.
    #[test]
    fn a_webp_counts_its_anmf_chunks_whatever_their_sizes(
        chunks in prop::collection::vec(
            (prop::sample::select(vec![b"ANMF", b"VP8X", b"ANIM", b"ALPH", b"VP8L"]), 0u32..24),
            0..8,
        ),
        claim in any::<u32>(),
    ) {
        let b = webp(&chunks);
        let anmf = chunks.iter().filter(|(c, _)| *c == b"ANMF").count() as u64;
        prop_assert_eq!(webp_frames(&b), anmf.max(1));
        // A chunk that claims more than is there ends the count.
        let mut lying = b.clone();
        lying.extend(b"ANMF");
        lying.extend(claim.to_le_bytes());
        prop_assert!(webp_frames(&lying) >= anmf.max(1));
    }

    /// 8ae9713f: the frames of a canvas fit when their pixels, 4 bytes each,
    /// come to the budget at most, counted without overflow.
    #[test]
    fn the_decoded_size_is_counted_without_overflow(
        width in any::<u32>(),
        height in any::<u32>(),
        frames in any::<u64>(),
    ) {
        let bytes = (u128::from(width) * u128::from(height) * 4).checked_mul(u128::from(frames.max(1)));
        let fits = bytes.is_some_and(|b| b <= u128::from(MAX_DECODED_BYTES));
        prop_assert_eq!(within_budget(width, height, frames), fits);
    }

    /// 4951b559: an image without a known extension is named by its bytes: a
    /// raster header names its format, anything else is taken for SVG.
    #[test]
    fn an_image_without_an_extension_is_named_by_its_header(
        head in prop::sample::select(vec![
            (&b"\x89PNG\r\n\x1a\n"[..], ImageFormat::Png),
            (&b"GIF89a"[..], ImageFormat::Gif),
            (&b"GIF87a"[..], ImageFormat::Gif),
            (&b"\xff\xd8\xff"[..], ImageFormat::Jpeg),
            (&b"BM"[..], ImageFormat::Bmp),
            (&b"<svg"[..], ImageFormat::Svg),
            (&b"<?xml"[..], ImageFormat::Svg),
        ]),
        rest in prop::collection::vec(any::<u8>(), 0..32),
        noise in prop::collection::vec(any::<u8>(), 0..32),
    ) {
        let (head, format) = head;
        prop_assert_eq!(format_in(&[head, &rest[..]].concat()), format);
        let _ = format_in(&noise);
    }
}
