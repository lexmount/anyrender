//! A [`vello_cpu`] backend for the [`anyrender`] 2D drawing abstraction
#![cfg_attr(docsrs, feature(doc_cfg))]

mod glyph;
mod image_cache;
mod image_convert;
mod image_renderer;
mod scene;
mod window_renderer;

#[cfg(feature = "filters")]
mod filters;

pub use glyph::{GlyphInkBounds, GlyphMeasurer, GlyphRepresentation};
pub use image_cache::ImageCacheConfig;
pub use image_renderer::VelloCpuImageRenderer;
pub use scene::VelloCpuScenePainter;

#[cfg(any(
    feature = "pixels_window_renderer",
    feature = "softbuffer_window_renderer"
))]
pub use window_renderer::*;

/// Check the complete graph against the CPU renderer used for scene replay.
pub fn supports_filter(filter: &anyrender::Filter) -> bool {
    #[cfg(feature = "filters")]
    {
        filters::supports(filter)
    }
    #[cfg(not(feature = "filters"))]
    {
        let _ = filter;
        false
    }
}

/// Check that every stage is an executable linear backdrop operation.
pub fn supports_backdrop_filter(filter: &anyrender::Filter) -> bool {
    supports_filter(filter)
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyrender::{
        Filter,
        filters::{FilterEffect, color_transformation::ColorMatrix},
    };

    #[test]
    fn capabilities_require_a_supported_graph_and_pipeline() {
        let enabled = cfg!(all(feature = "filters", not(feature = "multithreading")));
        let matrix = FilterEffect::ColorMatrix(ColorMatrix::grayscale(0.5));
        let bounds = kurbo::Rect::new(0., 0., 5., 4.);
        assert_eq!(
            supports_filter(&Filter::single(matrix.clone(), bounds)),
            enabled
        );
        assert!(!supports_filter(&Filter::new(bounds)));
        assert_eq!(
            supports_filter(&Filter::linear_list(
                [matrix.clone(), FilterEffect::blur(1.)],
                bounds
            )),
            enabled
        );
        let mut nonlinear = Filter::single(matrix.clone(), bounds);
        nonlinear.add_with_color_space(
            matrix,
            anyrender::filters::FilterInputs::NONE,
            anyrender::filters::FilterColorSpace::Srgb,
        );
        assert!(!supports_filter(&nonlinear));
    }
}

#[cfg(all(test, feature = "filters", not(feature = "multithreading")))]
mod backdrop_tests {
    use super::*;
    use anyrender::{
        Filter, ImageRenderer, PaintScene, Scene,
        filters::{FilterEffect, color_transformation::ColorMatrix},
    };
    use kurbo::{Affine, Rect};
    use peniko::{BlendMode, Fill, color::palette::css::RED};
    use std::sync::Arc;

    #[test]
    fn translated_replay_reads_prior_pixels_and_applies_every_stage() {
        let invert = FilterEffect::ColorMatrix(ColorMatrix([
            -1., 0., 0., 0., 1., 0., -1., 0., 0., 1., 0., 0., -1., 0., 1., 0., 0., 0., 1., 0.,
        ]));
        let graph = Filter::linear_list(
            [
                invert.clone(),
                FilterEffect::ColorMatrix(ColorMatrix::grayscale(1.)),
            ],
            Rect::new(0., 0., 5., 4.),
        );
        assert!(supports_backdrop_filter(&graph));
        assert!(supports_filter(&graph));
        let mut commands = Scene::new();
        commands.push_layer(
            Fill::NonZero,
            BlendMode::default(),
            1.,
            Affine::IDENTITY,
            &Rect::new(0., 0., 5., 4.),
            None,
            Some(Arc::new(graph)),
        );
        commands.pop_layer();
        let mut bytes = Vec::new();
        VelloCpuImageRenderer::new(16, 8).render_to_vec(
            |scene| {
                scene.fill(
                    Fill::NonZero,
                    Affine::IDENTITY,
                    RED,
                    None,
                    &Rect::new(0., 0., 16., 8.),
                    anyrender::AntiAliasing::Enabled,
                );
                scene.append_scene(commands, Affine::translate((6., 2.)));
            },
            &mut bytes,
        );
        let pixel = |x: usize| &bytes[(3 * 16 + x) * 4..][..4];
        assert_eq!(pixel(5), [255, 0, 0, 255]);
        assert_eq!(pixel(6), [201, 201, 201, 255]);
        assert_eq!(pixel(11), [255, 0, 0, 255]);
    }
}
