use anyrender::{
    Filter,
    filters::{EdgeMode, FilterColorSpace, FilterEffect, FilterId, FilterInput},
};
use vello_common::filter_effects::FilterPrimitive;

// Only accept a single linear sRGB chain with a shared filter region. Keep
// feature detection and replay on the same path without allocating during probes.
fn stages(filter: &Filter) -> Option<impl Iterator<Item = Option<FilterPrimitive>> + '_> {
    let nodes = filter.nodes();
    if cfg!(feature = "multithreading") || usize::from(filter.output().0) + 1 != nodes.len() {
        return None;
    }
    let region = nodes.first()?.region;
    Some(nodes.iter().enumerate().map(move |(i, node)| {
        let expected = i
            .checked_sub(1)
            .map(|id| FilterInput::Result(FilterId(id as u16)));
        if node.inputs.primary != expected
            || node.inputs.secondary.is_some()
            || (node.color_space != FilterColorSpace::Srgb
                && !matches!(
                    node.effect,
                    FilterEffect::Flood(_) | FilterEffect::Offset(_)
                ))
            || node.region != region
            || node.subregion != region
        {
            return None;
        }
        convert_filter_effect(&node.effect).filter(vello_cpu::supports_filter_primitive)
    }))
}

pub(crate) fn supports(filter: &Filter) -> bool {
    stages(filter).is_some_and(|mut stages| stages.all(|stage| stage.is_some()))
}

pub(crate) fn convert_filter(filter: &Filter) -> Option<vello_common::filter_effects::Filter> {
    use vello_common::filter_effects::{Filter, FilterGraph};
    let mut graph = FilterGraph::new();
    for stage in stages(filter)? {
        graph.add(stage?, None);
    }
    Some(Filter {
        graph: std::sync::Arc::new(graph),
    })
}

fn convert_filter_effect(effect: &FilterEffect) -> Option<FilterPrimitive> {
    Some(match effect {
        FilterEffect::Flood(color) => FilterPrimitive::Flood { color: *color },
        FilterEffect::GaussianBlur(blur) => FilterPrimitive::GaussianBlur {
            std_deviation_x: blur.std_deviation_x,
            std_deviation_y: blur.std_deviation_y,
            edge_mode: convert_edge_mode(blur.edge_mode),
        },
        // Vello has one standard deviation for both axes.
        FilterEffect::DropShadow(shadow) if shadow.std_deviation_x != shadow.std_deviation_y => {
            return None;
        }
        FilterEffect::DropShadow(shadow) => FilterPrimitive::DropShadow {
            dx: shadow.dx,
            dy: shadow.dy,
            std_deviation: shadow.std_deviation_x,
            color: shadow.color,
            edge_mode: convert_edge_mode(shadow.edge_mode),
        },
        FilterEffect::Offset(offset) => FilterPrimitive::Offset {
            dx: offset.x as f32,
            dy: offset.y as f32,
        },
        FilterEffect::ColorMatrix(matrix) => FilterPrimitive::ColorMatrix { matrix: matrix.0 },
        FilterEffect::ComponentTransfer(_component_transfer_filter) => return None,
        FilterEffect::Blend(_mode) => return None,
        FilterEffect::Composite(_composite_operator) => return None,
        FilterEffect::Morphology(_morphology_filter) => return None,
        FilterEffect::ConvolveMatrix(_convolution_kernel) => return None,
        FilterEffect::Turbulence(_turbulence_filter) => return None,
        FilterEffect::DisplacementMap(_displacement_map_filter) => return None,
        FilterEffect::Image(_external_image_source) => return None,
        FilterEffect::Tile => return None,
        FilterEffect::DiffuseLighting(_diffuse_lighting_filter) => return None,
        FilterEffect::SpecularLighting(_specular_lighting_filter) => return None,
    })
}

fn convert_edge_mode(edge_mode: EdgeMode) -> vello_common::filter_effects::EdgeMode {
    match edge_mode {
        EdgeMode::Duplicate => vello_common::filter_effects::EdgeMode::Duplicate,
        EdgeMode::Wrap => vello_common::filter_effects::EdgeMode::Wrap,
        EdgeMode::Mirror => vello_common::filter_effects::EdgeMode::Mirror,
        EdgeMode::None => vello_common::filter_effects::EdgeMode::None,
    }
}
