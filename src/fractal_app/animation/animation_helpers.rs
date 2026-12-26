use egui::{
    Pos2, Vec2,
    emath::{RectTransform, Rot2},
    vec2,
};

use crate::fractal_app::{
    animation::animation_structs_and_enums::{Animation, AnimationProgress, AnimationZoomStyle},
    structs_and_enums::PointVectorSegment,
    tools::scale_and_rotate_point,
};

// TODO: simple: remove and just do the math where called.
pub fn scale(reference: PointVectorSegment, target: PointVectorSegment) -> f32 {
    target.delta.length() / reference.delta.length()
}

/// Returns the center `A` of the spiral similarity that maps `source`
/// onto `image` (start to start, end to end).
///
/// With points and vectors read as complex numbers, where `u`, `v` are
/// the deltas and `B`, `C` the starts of `source`, `image`:
///
/// `A = (u·C - v·B) / (u - v)`
///
/// # Swapping the arguments
///
/// `source` and `image` can be swapped freely. Swapping exchanges
/// `u` with `v` and `B` with `C`, which flips the sign of both the
/// numerator and the denominator, leaving `A` unchanged. Geometrically,
/// the swapped call describes the inverse map, which has the same fixed
/// point.
///
/// The `None` check is symmetric too.
///
/// # Returns
///
/// `None` if `u ≈ v` (a pure translation or the identity, so there is no
/// unique center), including when both segments have zero length.
///
/// If only one segment has zero length, the center is its start point
/// (up to rounding).
pub fn spiral_similarity_center(
    source: &PointVectorSegment,
    image: &PointVectorSegment,
) -> Option<Pos2> {
    let mul = |a: Vec2, b: Vec2| vec2(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);

    let (u, v) = (source.delta, image.delta);
    let den = u - v;
    if den.length_sq() <= 1e-6 * u.length_sq().max(v.length_sq()) {
        return None;
    }

    let num = mul(u, image.start.to_vec2()) - mul(v, source.start.to_vec2());
    let a = mul(num, vec2(den.x, -den.y)) / den.length_sq();
    Some(a.to_pos2())
}

// /// returns the [`Branch`] that matches the given path through transformations
// ///
// /// Example is wrong because of mirrored transformations.
// ///
// /// e.g.: When given [1,2,0] it will follow this path:
// /// - second (index = 1) generator branch
// /// - third child of that branch
// /// - first child of that branch => This will be returned
// ///
// ///
// pub fn branch_by_path(
//     trunk: &Branch,
//     transformations: &[BranchTransformation>,
//     p: Vec<usize>,
// ) -> Branch {
//     for node in p {
//         let branch = *trunk;
//         // copied from: `paint_fractal_lines`
//         for parent_branch in &branches {
//             for &transformation in transformations {
//                 let current_branch = parent_branch.child(transformation);
//                 paint_line(&current_branch);
//                 // Criterion bench (2 ^ 19 test): wrapping in `if` gives a 8 - 12% improvement.
//                 if d < max_depth {
//                     new_branches.push(current_branch);
//                 }
//             }
//         }
//     }
//     Branch::from_point_vector_segment(point_vector_segment)
// }

pub fn custom_center_translation(
    animation: &Animation,
    center: Pos2,
    cycle_scale: f32,
    progress: AnimationProgress,
    to_screen: RectTransform,
) -> Option<Vec2> {
    if let AnimationZoomStyle::CustomZoomCenter(Some(custom_zoom_center)) =
        animation.animation_zoom_style
    {
        let true_scale = cycle_scale.powf(progress.elapsed_cycles as f32);
        let true_rotation = Rot2::from_angle(0.0);
        let global_custom_center = to_screen * custom_zoom_center;
        let new_global_custom_c =
            scale_and_rotate_point(global_custom_center, center, true_scale, true_rotation);
        Some(global_custom_center - new_global_custom_c) // translates the new onto the old custom zoom center
    } else {
        None
    }
}
