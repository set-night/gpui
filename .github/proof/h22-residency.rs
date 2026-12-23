use super::DirectWriteTextSystem;
use anyhow::Result;
use gpui::{
    Font, FontFeatureTag, FontFeatures, FontRun, FontWeight, LineLayout, PlatformTextSystem, font,
    px,
};
use std::{
    borrow::Cow,
    hash::{DefaultHasher, Hash, Hasher},
    hint::black_box,
    sync::atomic::{AtomicUsize, Ordering},
    time::Instant,
};

pub(super) static CREATED: AtomicUsize = AtomicUsize::new(0);

fn layout_fingerprint(layout: &LineLayout, fingerprint: &mut DefaultHasher) {
    for metric in [
        layout.font_size,
        layout.width,
        layout.ascent,
        layout.descent,
    ] {
        metric.as_f32().to_bits().hash(fingerprint);
    }
    layout.len.hash(fingerprint);
    layout.runs.len().hash(fingerprint);
    assert!(!layout.runs.is_empty());
    for run in &layout.runs {
        run.font_id.hash(fingerprint);
        run.glyphs.len().hash(fingerprint);
        for glyph in run.glyphs.iter() {
            glyph.id.hash(fingerprint);
            glyph.index.hash(fingerprint);
            glyph.position.x.as_f32().to_bits().hash(fingerprint);
            glyph.position.y.as_f32().to_bits().hash(fingerprint);
            glyph.is_emoji.hash(fingerprint);
        }
    }
}

#[test]
#[ignore]
fn directwrite_typography_residency_proof() -> Result<()> {
    let variant_kind = std::env::var("GPUI_H22_VARIANT_KIND")?;
    let variant_count: usize = std::env::var("GPUI_H22_VARIANTS")?.parse()?;
    let display_every: usize = std::env::var("GPUI_H22_DISPLAY_EVERY")?.parse()?;
    let fonts = DirectWriteTextSystem::new()?;
    fonts.add_fonts(vec![Cow::Borrowed(include_bytes!(
        "../../gpui/test_fonts/GpuiTestFeatures.ttf"
    ))])?;
    let ss01 = FontFeatureTag::expect_valid(*b"ss01");
    let cv01 = FontFeatureTag::expect_valid(*b"cv01");
    let hot_font = Font {
        features: FontFeatures::new([(ss01, 1)]),
        ..font("GpuiTestFeatures")
    };
    let hot_id = fonts.font_id(&hot_font)?;
    let plain_id = fonts.font_id(&font("GpuiTestFeatures"))?;
    let arial = fonts.font_id(&font("Arial"))?;
    let single = |id| {
        fonts.layout_line(
            "k",
            px(16.),
            &[FontRun {
                font_id: id,
                len: 1,
            }],
        )
    };
    let mixed = |id| {
        let tail = " e\u{0301} fi العربية ▶";
        fonts.layout_line(
            "k e\u{0301} fi العربية ▶",
            px(16.),
            &[
                FontRun {
                    font_id: id,
                    len: 1,
                },
                FontRun {
                    font_id: arial,
                    len: tail.len(),
                },
            ],
        )
    };
    assert_ne!(
        single(hot_id).runs[0].glyphs[0].id,
        single(plain_id).runs[0].glyphs[0].id
    );
    let exact_reference = format!("{:?}", mixed(hot_id));
    let mut initial = DefaultHasher::new();
    layout_fingerprint(&mixed(hot_id), &mut initial);
    let initial = initial.finish();
    for _ in 0..64 {
        black_box(mixed(hot_id));
    }

    let mut fingerprint = DefaultHasher::new();
    let allocations_before = CREATED.load(Ordering::Relaxed);
    let started = Instant::now();
    for variant in 1..=variant_count {
        let descriptor = match variant_kind.as_str() {
            "features" => Font {
                features: FontFeatures::new([(ss01, variant as u32 % 2), (cv01, variant as u32)]),
                ..font("GpuiTestFeatures")
            },
            "weight" => Font {
                weight: FontWeight(100.0 + variant as f32),
                ..font("Arial")
            },
            _ => anyhow::bail!("unknown font variant kind"),
        };
        let variant_id = fonts.font_id(&descriptor)?;
        variant_id.hash(&mut fingerprint);
        if variant % display_every == 0 {
            layout_fingerprint(&mixed(variant_id), &mut fingerprint);
        }
    }
    let churn_ns = started.elapsed().as_nanos();
    let churn_allocations = CREATED.load(Ordering::Relaxed) - allocations_before;
    let resident_after_churn = resident(&fonts);
    assert_eq!(fonts.font_id(&hot_font)?, hot_id);
    let mut revisited = DefaultHasher::new();
    layout_fingerprint(&mixed(hot_id), &mut revisited);
    assert_eq!(revisited.finish(), initial);
    assert_eq!(format!("{:?}", mixed(hot_id)), exact_reference);
    let mut hot_batches = Vec::new();
    let allocations_before = CREATED.load(Ordering::Relaxed);
    for _ in 0..9 {
        let started = Instant::now();
        for _ in 0..128 {
            black_box(mixed(hot_id));
        }
        hot_batches.push(started.elapsed().as_nanos() / 128);
    }
    let hot_allocations = CREATED.load(Ordering::Relaxed) - allocations_before;
    hot_batches.sort_unstable();

    let mut many_runs = Vec::new();
    for variant in 1..=96 {
        many_runs.push(FontRun {
            font_id: fonts.font_id(&Font {
                features: FontFeatures::new([(ss01, variant % 2), (cv01, variant + 4096)]),
                ..font("GpuiTestFeatures")
            })?,
            len: 1,
        });
    }
    let many = fonts.layout_line(&"k".repeat(many_runs.len()), px(16.), &many_runs);
    let expected = [
        single(plain_id).runs[0].glyphs[0].id,
        single(hot_id).runs[0].glyphs[0].id,
    ];
    assert_eq!(
        many.runs
            .iter()
            .flat_map(|run| run.glyphs.iter())
            .map(|glyph| glyph.id)
            .collect::<Vec<_>>(),
        (1..=many_runs.len())
            .map(|index| expected[index % 2])
            .collect::<Vec<_>>(),
    );
    println!("H22_TEXT {exact_reference} {many:?}");
    println!(
        "H22_METRICS {} {} {} {} {} {} {} {:016x} {:016x}",
        variant_count,
        display_every,
        resident_after_churn,
        churn_allocations,
        churn_ns,
        hot_allocations,
        hot_batches[4],
        fingerprint.finish(),
        initial
    );
    Ok(())
}
