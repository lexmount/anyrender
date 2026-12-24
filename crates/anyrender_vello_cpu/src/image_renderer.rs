use crate::{ImageCacheConfig, VelloCpuScenePainter};
use anyrender::{ImageRenderer, RenderContext as AnyRenderContext};
use debug_timer::debug_timer;
use std::ops::Range;
use vello_cpu::{PixmapMut, RasterizerSettings, ResetOptions};

pub struct VelloCpuImageRenderer {
    scene: VelloCpuScenePainter,
}

impl VelloCpuImageRenderer {
    /// Create a renderer with a custom image cache configuration.
    pub fn with_image_cache_config(width: u32, height: u32, config: ImageCacheConfig) -> Self {
        Self {
            scene: VelloCpuScenePainter::with_image_cache_config(
                width as u16,
                height as u16,
                config,
            ),
        }
    }

    /// Enable or disable caching of rasterized glyphs in Vello's glyph atlas.
    ///
    /// Defaults to `false`.
    ///
    /// Note: Vello considers atlas-backed glyph caching experimental.
    pub fn set_glyph_caching(&mut self, enabled: bool) {
        self.scene.set_glyph_caching(enabled);
    }

    /// Drop all cached image conversions.
    pub fn clear_image_cache(&mut self) {
        self.scene.clear_image_cache();
    }
    /// Render a full-width range of device rows into a tightly packed RGBA
    /// slice. Draw in the original scene coordinates. Only the destination
    /// moves, so an edge has the same subpixel coverage as in a full render.
    ///
    /// As with `ImageRenderer::render`, reset the renderer before recording
    /// a new scene. An empty range still calls the draw callback.
    ///
    /// # Panics
    ///
    /// Panics if the rows are outside the scene or the slice length differs
    /// from the scene width times the number of requested rows times four.
    pub fn render_rows(
        &mut self,
        rows: Range<u32>,
        draw_fn: impl FnOnce(&mut VelloCpuScenePainter),
        buffer: &mut [u8],
    ) {
        let ctx = &self.scene.render_ctx;
        assert!(rows.start <= rows.end && rows.end <= u32::from(ctx.height()));
        let target = PixmapMut::new(ctx.width(), (rows.end - rows.start) as u16, buffer)
            .expect("incorrect row buffer size");
        debug_timer!(timer, feature = "log_frame_times");

        draw_fn(&mut self.scene);
        timer.record_time("cmds");

        self.scene.render_ctx.flush();
        timer.record_time("flush");
        if rows.is_empty() {
            self.scene.maintain();
            return;
        }

        self.scene.render_ctx.render_with(
            target,
            &mut self.scene.resources,
            RasterizerSettings {
                offset: (0, -(rows.start as i32)),
                ..Default::default()
            },
        );
        timer.record_time("render");

        self.scene.maintain();
        timer.record_time("maintain");

        timer.print_times("vello_cpu: ");
    }
}

impl AnyRenderContext for VelloCpuImageRenderer {}
impl ImageRenderer for VelloCpuImageRenderer {
    type ScenePainter<'a> = VelloCpuScenePainter;

    fn new(width: u32, height: u32) -> Self {
        Self {
            scene: VelloCpuScenePainter::new(width as u16, height as u16),
        }
    }

    fn resize(&mut self, width: u32, height: u32) {
        self.scene.render_ctx.reset_with(ResetOptions {
            size: Some((width as u16, height as u16)),
            ..Default::default()
        });
    }

    fn reset(&mut self) {
        self.scene.render_ctx.reset();
    }

    fn render<F: FnOnce(&mut Self::ScenePainter<'_>)>(&mut self, draw_fn: F, buffer: &mut [u8]) {
        let height = self.scene.render_ctx.height();
        self.render_rows(0..u32::from(height), draw_fn, buffer);
    }

    fn render_to_vec<F: FnOnce(&mut Self::ScenePainter<'_>)>(
        &mut self,
        draw_fn: F,
        buffer: &mut Vec<u8>,
    ) {
        let width = self.scene.render_ctx.width();
        let height = self.scene.render_ctx.height();
        buffer.resize(width as usize * height as usize * 4, 0);
        self.render(draw_fn, buffer);
    }
}
