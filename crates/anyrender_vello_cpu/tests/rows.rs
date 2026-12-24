use anyrender::{AntiAliasing, ImageRenderer, PaintScene};
use anyrender_vello_cpu::{VelloCpuImageRenderer, VelloCpuScenePainter};
use kurbo::{Affine, Rect};
use peniko::{Color, Fill};

fn draw(scene: &mut VelloCpuScenePainter) {
    scene.fill(
        Fill::NonZero,
        Affine::new([1., 1., 0., 1., 4., 300.]),
        Color::BLACK,
        None,
        &Rect::new(0., 0., 17.33_f32.into(), 23.),
        AntiAliasing::Enabled,
    );
}

#[test]
fn row_targets_keep_the_original_edge_coverage() {
    let mut frame = vec![0; 96 * 600 * 4];
    VelloCpuImageRenderer::new(96, 600).render(draw, &mut frame);
    assert!(frame.iter().any(|&channel| channel != 0));
    for rows in [0..304, 256..512, 297..343, 315..600, 600..600] {
        let mut output = vec![37; 96 * rows.len() * 4];
        VelloCpuImageRenderer::new(96, 600).render_rows(rows.clone(), draw, &mut output);
        let span = rows.start as usize * 96 * 4..rows.end as usize * 96 * 4;
        assert_eq!(output.as_slice(), &frame[span]);
    }
}

#[test]
#[should_panic(expected = "incorrect row buffer size")]
fn row_output_requires_a_tightly_packed_slice() {
    VelloCpuImageRenderer::new(96, 600).render_rows(256..512, draw, &mut [0; 4]);
}

#[test]
fn empty_target_still_records_the_scene() {
    let mut invoked = false;
    VelloCpuImageRenderer::new(8, 8).render_rows(4..4, |_| invoked = true, &mut []);
    assert!(invoked);
}
