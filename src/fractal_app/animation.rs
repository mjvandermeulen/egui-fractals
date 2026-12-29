// TODO!!!! merge this file with animation_helpers

use egui::{Pos2, Vec2, emath::Rot2};

use crate::fractal_app::{
    animation::{
        animation_helpers::spiral_similarity_center, animation_structs_and_enums::AnimationProgress,
    },
    paint_fractal_helpers::segments_from_path,
    structs_and_enums::SegmentTransformation,
};

use super::structs_and_enums::PointVectorSegment;

// TODO check if these need to be pub
/// The rotation here is a pure non-scaling rotation.
/// This is easier to read and performance is not an issue here.
pub mod animation_helpers;
pub mod animation_structs_and_enums;
pub mod player_state;

#[must_use]
pub fn scale_rotate_and_translate_segments(
    segments: Vec<PointVectorSegment>,
    center: Pos2,
    rotation: Rot2,
    scale: f32,
    translation: Option<Vec2>,
) -> Vec<PointVectorSegment> {
    let translation = translation.unwrap_or(Vec2::ZERO);
    segments
        .into_iter()
        .map(|segment| PointVectorSegment {
            start: center + rotation * (segment.start - center) * scale + translation,
            delta: rotation * segment.delta * scale,
        })
        .collect()
}

#[must_use]
fn spiral_similarity_segments_from_segment_pair(
    segments: Vec<PointVectorSegment>,
    source_segment: PointVectorSegment,
    target_segment: PointVectorSegment,
) -> Vec<PointVectorSegment> {
    let Some(center) = spiral_similarity_center(&source_segment, &target_segment) else {
        log::warn!("No spiral similarity center; returning segments unchanged");
        return segments;
    };

    let rotation = Rot2::from_angle(target_segment.delta.angle() - source_segment.delta.angle());
    let scale = target_segment.delta.length() / source_segment.delta.length();

    segments
        .into_iter()
        .map(|segment| PointVectorSegment {
            start: center + rotation * (segment.start - center) * scale,
            delta: rotation * segment.delta * scale,
        })
        .collect()
}

#[must_use]
pub fn adjust_step(
    segments: Vec<PointVectorSegment>, // consume. Segments go through a pipeline. Don't allow resuse (forking).
    transformations: &[SegmentTransformation],
    progress: &Option<AnimationProgress>,
    path: &[usize],
) -> Vec<PointVectorSegment> {
    let Some(progress) = progress else {
        return segments;
    };
    let step = progress.step_adjustment;
    match step {
        ..0 => {
            log::info!("NEGATIVE step_adjustment: {step}");
            if let Some((_parent, source)) =
                // TODO!!!!!!!!: I'm not sure -step is is right. think it through!!!!!!
                segments_from_path(&segments, transformations, path, -step as usize)
            {
                let target = segments[0];
                spiral_similarity_segments_from_segment_pair(segments, source, target)
            } else {
                segments
            }
        } // TODO!!!!!!!
        0 => {
            log::info!("0 step_adjustment: {step}");
            segments
        }
        1.. => {
            log::info!("POSITIVE step_adjustment: {step}");
            // project the initiator segment[0] to the fractal branch reached by following the path to `path[step]`
            if let Some((_parent, target)) =
                segments_from_path(&segments, transformations, path, step as usize)
            {
                let source = segments[0];
                spiral_similarity_segments_from_segment_pair(segments, source, target)
            } else {
                segments
            }
        }
    }
}
