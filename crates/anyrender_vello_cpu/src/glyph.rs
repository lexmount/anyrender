//! Prepared glyph measurement for CPU painting and its bounded fallbacks.

use anyrender::{Glyph, NormalizedCoord};
use glifo::{FontEmbolden, GlyphPrepCache, GlyphRunBuilder};
use kurbo::{Affine, Diagonal2, Stroke, Vec2};
use peniko::FontData;

pub use glifo::{GlyphInkBounds, GlyphRepresentation};

/// A reusable glyph measurer that owns the backend's preparation caches.
///
/// Measuring does not draw or allocate an atlas. Cache maintenance is performed
/// automatically; the font-engine builders and caches remain private.
#[derive(Debug, Default)]
pub struct GlyphMeasurer {
    cache: GlyphPrepCache,
}

impl GlyphMeasurer {
    /// Measure one result per glyph with the same parameters as CPU glyph drawing.
    /// Synthetic weight and stroke width are local pixels before either transform.
    /// `stroke` adds conservative outline stroke ink to the fill bounds.
    #[allow(
        clippy::too_many_arguments,
        reason = "Mirrors PaintScene::draw_glyphs parameters."
    )]
    pub fn measure(
        &mut self,
        font: &FontData,
        font_size: f32,
        hint: bool,
        normalized_coords: &[NormalizedCoord],
        embolden: Vec2,
        stroke: Option<&Stroke>,
        transform: Affine,
        glyph_transform: Option<Affine>,
        glyphs: impl Iterator<Item = Glyph> + Clone,
    ) -> Vec<GlyphInkBounds> {
        self.cache.maintain();
        let pixel_snap = if hint {
            anyrender::GlyphPixelSnap::Hinted
        } else {
            anyrender::GlyphPixelSnap::None
        };
        let snap = crate::scene::GlyphOriginSnap::new(transform, font_size, embolden, pixel_snap);
        GlyphRunBuilder::new(font.clone(), transform, Default::default(), ())
            .font_size(font_size)
            .hint(hint)
            .normalized_coords(normalized_coords)
            .font_embolden(FontEmbolden::new(Diagonal2::new(embolden.x, embolden.y)))
            .glyph_transform(glyph_transform.unwrap_or_default())
            .ink_bounds(
                glyphs.map(|glyph| glifo::Glyph {
                    id: glyph.id,
                    x: snap.map_or(glyph.x, |snap| snap.x(glyph.x)),
                    y: snap.map_or(glyph.y, |snap| snap.y(glyph.y)),
                }),
                &mut self.cache,
                stroke,
            )
    }

    /// Release the stored glyph preparations.
    pub fn clear(&mut self) {
        self.cache.clear();
    }
}
