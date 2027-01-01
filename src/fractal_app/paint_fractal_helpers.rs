use std::vec;

use egui::{Color32, Painter, Rect, Shape, Stroke};

use crate::fractal_app::animation::animation_structs_and_enums::{AnimationProgress, Triangle};

use super::structs_and_enums::{Fractal, PointVectorSegment, SegmentTransformation};

/// takes the global design segments
pub fn transformations_from_design(
    fractal: &Fractal,
    design_segments: &[PointVectorSegment], // global
) -> Vec<SegmentTransformation> {
    let initiator = design_segments[0];
    design_segments[1..]
        .iter()
        // use flatmap, because every iteration yields a vec, since it can create a mirrored transformation as well.
        .flat_map(|line| {
            let mirror_twins: &[bool] = if fractal.mirror {
                &[false, true]
            } else {
                &[false] // nothing mirrored
            };
            mirror_twins.iter().map(|&mirrored| {
                SegmentTransformation::from_point_vector_segments(&initiator, *line, mirrored)
            })
        })
        .collect()
}

/// OBSOLETE DOCTEXT
///
/// Returns the `(parent, child)` [`PointVectorSegment`]s reached after `step`
/// transformations, starting from the initiator (`design_segments[0]`).
///
/// Each entry in `path` is an index into `transformations`, applied to the
/// segment produced by the previous one. `path` repeats if `step` exceeds its
/// length. The child is the final segment, and the parent is the segment it
/// was transformed from.
///
/// e.g. `path = [1, 5, 2, 6]` with `step = 4`:
/// - the initiator is transformed by `transformations[1]`
/// - that result is transformed by `transformations[5]`
/// - that result is transformed by `transformations[2]`, yielding the parent
/// - the parent is transformed by `transformations[6]`, yielding the child
///
/// With `step = 5`, `transformations[1]` is then applied again.
///
/// If `path` is empty or `step` is 0, both parent and child are the initiator.
///
/// Returns `None` if there are fewer than two design segments, or if a
/// visited `path` entry is out of range for `transformations`.
///
// TODO: move to helpers.rs
pub fn target_segment_from_path(
    design_segments: &[PointVectorSegment],
    transformations: &[SegmentTransformation],
    path: &[usize],
    step: isize,
) -> Option<PointVectorSegment> {
    // #[expect(clippy::cast_possible_wrap, clippy::cast_possible_truncation)]
    // let path_len = path.len() as i32;
    // assert!(
    //     step > -path_len && step <= path_len,
    //     "step should not be out of range (-path.len, path.len()].  step = {step}"
    // );
    if design_segments.len() < 2 {
        return None;
    }

    let initiator = design_segments[0];
    if step < 0 {
        let step = -step as usize;
        path.iter()
            .rev()
            .cycle() // ugly, but at times step is too negative, when quickly changing the view...
            .take(step)
            .try_fold(initiator, |target, &t| {
                let next = target.transform_inverse(*transformations.get(t)?);
                Some(next)
            })
    } else {
        let step = step as usize;
        path.iter()
            .cycle() // ugly, but at times step is too large, when quickly changing the view...
            .take(step)
            .try_fold(initiator, |target, &t| {
                // NOTE the `?`
                let next = target.transform(*transformations.get(t)?);
                Some(next)
            })
    }
}

const RAINBOW_COLORS: [Color32; 6] = [
    Color32::from_rgb(255, 0, 0),   // Red
    Color32::from_rgb(255, 127, 0), // Orange
    Color32::from_rgb(255, 255, 0), // Yellow
    Color32::from_rgb(0, 255, 0),   // Green
    Color32::from_rgb(0, 0, 255),   // Blue
    Color32::from_rgb(139, 0, 255), // Magenta (a more visually distinct purple)
];
// const OLD_RAINBOW_COLORS: [Color32; 6] = [Color32::RED,Color32::ORANGE,Color32::YELLOW,Color32::GREEN,Color32::BLUE,Color32::MAGENTA];
#[must_use]
pub fn line_color(depth: usize, color_offset: i128, fractal: &Fractal) -> (Color32, Color32) {
    if !fractal.rainbow {
        return (Color32::BLACK, Color32::RED);
    }
    let offset = if fractal.replace_line {
        0
    } else {
        color_offset
    };
    (
        RAINBOW_COLORS[(depth as i128 + offset).rem_euclid(RAINBOW_COLORS.len() as i128) as usize],
        Color32::BLACK,
    )
}

pub fn paint_line_generator(
    shapes: &mut Vec<Shape>,
    rect: Rect,
    fractal: &Fractal,

    depth: usize,
    max_depth: usize,
) -> impl FnMut(&PointVectorSegment, Color32) {
    let final_depth = depth == max_depth;
    move |segment: &PointVectorSegment, color: Color32| {
        let width = if fractal.replace_line {
            if final_depth {
                fractal.fixed_final_line_width
            } else {
                return; // only the final iteration is drawn
            }
        } else {
            segment.length() * fractal.initiator_width_length_ratio
        };
        let line = segment.line();
        // culling (allowing for line width)
        if rect.intersects(Rect::from_two_pos(line[0], line[1]).expand(width / 2.0)) {
            shapes.push(Shape::line_segment(line, (width, color)));
        }
    }
}

// OLD COMMENTS:
// Mutates a Vec of Shapes representing the fractal lines painted within the given rect,
// starting AFTER the initiator line, applying the given transformations up to the specified max_depth.
// Aug 30th: This needs to take a closure, since that closure is used in the parallel version and in fractal_app (when bypassing parallelization).
// Oct 9th: bypassing parallelization is still not implemented yet :)
// Nov 1 2026: parallelization has been removed. No increase in speed.
#[must_use]
pub fn paint_fractal_lines(
    rect: Rect,
    trunk: PointVectorSegment,
    fractal: &Fractal,
    transformations: &[SegmentTransformation],
    max_depth: usize,
    animation_progress: &Option<AnimationProgress>,
) -> Vec<Shape> {
    let mut shapes = Vec::new();

    let path = &fractal.animation.path;
    let color_offset = match animation_progress {
        Some(progress) => {
            progress.loop_repetitions * path.len() as i128
                + if fractal.animation.stepping_needed() {
                    progress.step_adjustment as i128
                } else {
                    0
                }
        }
        None => 0,
    };
    let (_color, accent_color) = line_color(0, color_offset, fractal);

    paint_line_generator(&mut shapes, rect, fractal, 0, max_depth)(&trunk, accent_color); // generate closure and call immediately LEARN
    let mut branches: Vec<PointVectorSegment> = vec![trunk];
    let mut new_branches: Vec<PointVectorSegment> = Vec::new();

    #[expect(clippy::cast_possible_wrap)]
    let offset: usize = if fractal.animation.stepping_needed()
        && let Some(p) = animation_progress
    {
        p.step_adjustment.rem_euclid(path.len() as isize) as usize
    } else {
        0
    };
    let mut path_branch: usize = 0;
    let mut next_path_branch: usize = 0;
    let t_count = transformations.len();
    // ti: transformations index
    for (d, &ti) in (1..=max_depth).zip(path.iter().cycle().skip(offset)) {
        let (mut color, accent_color) = line_color(d, color_offset, fractal);
        if d == max_depth
            && !fractal.replace_line
            && let Some(animation_progress) = animation_progress
            // NOTE: not tested. stepping needed is replacing the old retired anim started
            && fractal.animation.stepping_needed()
        {
            let phase = animation_progress.phase();
            // TODO: make the line grow in length, instead of fade in :)
            color = color.gamma_multiply(phase * phase); // TODO play with this. Maybe just p * p or just p or p.powf(1.5)?
        }
        let mut paint_line = paint_line_generator(&mut shapes, rect, fractal, d, max_depth);

        if d < max_depth {
            new_branches.clear();
            new_branches.reserve(branches.len() * t_count);
        }
        let mut c;

        for (i, parent_branch) in branches.iter().enumerate() {
            for (j, &transformation) in transformations.iter().enumerate() {
                if i == path_branch && j == ti {
                    next_path_branch = i * t_count + j;
                    c = accent_color;
                } else {
                    c = color;
                }
                let current_branch = parent_branch.transform(transformation);
                paint_line(&current_branch, c);
                // Criterion bench (2 ^ 19 test): wrapping in `if` gives a 8 - 12% improvement.
                if d < max_depth {
                    new_branches.push(current_branch);
                }
            }
        }

        std::mem::swap(&mut branches, &mut new_branches);
        path_branch = next_path_branch;
    }
    shapes
}

pub fn paint_spiral_identity_triangle_under_the_hood(
    painter: &Painter,
    spiral_similarity_trangle: &Option<Triangle>,
    do_paint: bool,
) {
    if do_paint
        && let Some(&Triangle {
            a: center,
            b: point,
            c: point_image,
        }) = spiral_similarity_trangle.as_ref()
    {
        painter.line_segment([center, point], Stroke::new(2.0, Color32::GREEN));
        painter.line_segment([center, point_image], Stroke::new(2.0, Color32::RED));
    }
}
