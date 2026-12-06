use egui::{Color32, Painter, Pos2, Response, Stroke, emath::RectTransform};

use super::structs_and_enums::PointVectorSegment;
use super::{FractalApp, LineHandles, LinesStyle, ReversibleLine, structs_and_enums::UiState};

// pub fn paint_line_handles(
//     painter: &Painter,
//     to_screen: &RectTransform,
//     design_lines: &[DesignLine],
// ) {
//     for design_line in design_lines {
//         for (i, pos) in design_line.line.iter().enumerate() {
//             let center = to_screen * *pos;
//             let r = if i == 0 { 0.02 } else { 0.015 };
//             let radius = r * to_screen.scale().x; // Assuming uniform scaling. AI is clever
//             if i == 0 {
//                 painter.circle_filled(center, radius, Color32::BLACK);
//             } else {
//                 let stroke = Stroke::new(1.0, Color32::BLACK);
//                 painter.circle_stroke(center, radius, stroke);
//             }
//         }
//     }
// }

pub fn closest_line_handle(
    local_pos: Pos2,
    dl: &ReversibleLine,
    threshold: f32,
) -> Option<(usize, f32)> {
    let mut min = threshold;
    let mut result: Option<(usize, f32)> = None;
    for (end_index, end_point) in dl.line.iter().enumerate() {
        let d = local_pos.distance(*end_point);
        if d <= min {
            min = d;
            result = Some((end_index, min));
        }
    }
    result
}
pub fn hovered_line_handle(t: f32) -> LineHandles {
    match t {
        0.0..=0.25 => LineHandles::SingleHandle(0),
        0.25..0.75 => LineHandles::BothHandles,
        _ => LineHandles::SingleHandle(1),
    }
}

pub fn closest_handle(pos: Pos2, dlines: &[ReversibleLine], threshold: f32) -> Option<[usize; 2]> {
    let mut min = threshold;
    let mut nearest_handle: Option<[usize; 2]> = None;
    for (i, dl) in dlines.iter().enumerate() {
        if let Some((closest, dist)) = closest_line_handle(pos, dl, min) {
            min = dist;
            nearest_handle = Some([i, closest]);
        }
    }
    nearest_handle
}

pub fn reversible_lines_to_global_line_vectors(
    local_canvas_lines: &[ReversibleLine],
    to_screen: RectTransform,
) -> Vec<PointVectorSegment> {
    local_canvas_lines
        .iter()
        .map(|design_line| PointVectorSegment::from_reversible_line(*design_line, to_screen))
        .collect()
}

/// Distance from point `p` to the segment `[a, b]`.
///
/// Returns `(distance, t)`, where `t` is the position of the closest point on
/// the segment, clamped to `0.0..=1.0` (`0.0` at `a`, `1.0` at `b`, `0.5` in the middle).
/// A zero-length segment returns `t = 0.5`.
#[expect(clippy::many_single_char_names)] // LEARN from Claude: expect VS allow: expect will complain once the issue is fixed, and you can remove the attribute
fn distance_to_line(p: Pos2, [a, b]: [Pos2; 2]) -> (f32, f32) {
    let v = b - a; // Segment vector
    let u = p - a; // Vector to point

    let v_len_sq = v.length_sq();
    if v_len_sq == 0.0 {
        return (p.distance(a), 0.5); // Segment is a single point
    }

    // Project vector u onto v to get parameter t
    let t = u.dot(v) / v_len_sq;

    // Clamp t to keep the closest point on the segment
    let t_clamped = t.clamp(0.0, 1.0);

    // Calculate closest point coordinates
    let closest_point = a + v * t_clamped;

    // Return Euclidean distance and t
    (p.distance(closest_point), t_clamped)
}

/// Finds the design line nearest to `local_pos`, within `threshold`.
///
/// Returns `(line_index, t)`, where `t` is the position of the closest point
/// on that line (`0.0..=1.0`, see [`distance_to_line`]), or `None` if no line
/// is within `threshold`. On equal distances, the later line wins.
///
/// `skip` is the number of lines to ignore at the start of `design_lines`,
/// e.g. `1` to ignore the base line.
pub fn closest_line(
    local_pos: Pos2,
    design_lines: &[ReversibleLine],
    threshold: f32,
    skip: usize, // e.g.: To skip the iterator, set skip to 1.
) -> Option<(usize, f32)> {
    let mut min: f32 = threshold;
    let mut nearest: Option<(usize, f32)> = None;
    for (line_index, design_line) in design_lines.iter().enumerate().skip(skip) {
        let (d, t) = distance_to_line(local_pos, design_line.line);
        if d <= min {
            min = d;
            nearest = Some((line_index, t));
        }
    }
    nearest
}

/// Paints a line segment in `color`, with the last 20% in black to show its direction.
///
/// The stroke width is the segment's length times `width_length_ratio`.
pub fn paint_directed_line_segment(
    painter: &Painter,
    dvec: &PointVectorSegment,
    width_length_ratio: f32,
    color: Color32,
) {
    let width = dvec.delta.length() * width_length_ratio;
    let ratio = 0.2;
    let color_division_point = dvec.start + (1.0 - ratio) * dvec.delta;
    painter.line_segment(
        [dvec.start, color_division_point],
        Stroke::new(width, color),
    );
    painter.line_segment(
        [color_division_point, dvec.start + dvec.delta],
        Stroke::new(width, Color32::BLACK),
    );
}

/// Moves the dragged handle(s) of `line` by the current drag delta (scaled down by
/// `fine_tune`), respecting the current [`LinesStyle`]:
///
/// - `Free`: only the dragged handle moves.
/// - `Tree`: all lines share the base line's tip, so dragging a line's start
///   moves the base tip instead, and dragging the base tip moves every line's start.
/// - `Loop`: consecutive lines stay connected, so the neighbouring line's
///   handle moves along.
pub fn continue_dragging_line_handle(
    fractal_app: &mut FractalApp,
    from_screen: RectTransform,
    to_screen: RectTransform,
    click_and_drag_response: &Response,
    line: usize,
    handles: &LineHandles,
) {
    let fractal = &mut fractal_app.fractals[fractal_app.fractal_index];

    let target_handles: Vec<(usize, usize, Pos2)> = match handles {
        LineHandles::SingleHandle(end_index) => {
            vec![(
                line,
                *end_index,
                from_screen
                    * (to_screen * fractal.design_lines[line].line[*end_index]
                        + click_and_drag_response.drag_delta() / fractal_app.fine_tune),
            )]
        }
        LineHandles::BothHandles => {
            let mut handles = vec![];
            for end_index in 0..=1 {
                handles.push((
                    line,
                    end_index,
                    from_screen
                        * (to_screen * fractal.design_lines[line].line[end_index]
                            + click_and_drag_response.drag_delta() / fractal_app.fine_tune),
                ));
            }
            handles
        }
    };
    for (mut line_index, mut handle_index, new_pos) in target_handles {
        match fractal.lines_style {
            LinesStyle::Free => {
                fractal.design_lines[line_index].line[handle_index] = new_pos;
            }
            LinesStyle::Tree => {
                if line_index != 0 && handle_index == 0 {
                    line_index = 0;
                    handle_index = 1;
                }
                fractal.design_lines[line_index].line[handle_index] = new_pos;
                if line_index == 0 && handle_index == 1 {
                    fractal
                        .design_lines
                        .iter_mut()
                        .skip(1)
                        .for_each(|d_line| d_line.line[0] = new_pos);
                }
            }
            LinesStyle::Loop => {
                if handle_index == 0 {
                    // move the previous line tip (index == 1)
                    line_index = (line_index + fractal.design_lines.len() - 1)
                        % (fractal.design_lines.len());
                }
                fractal.design_lines[line_index].line[1] = new_pos;
                let next_line_index = (line_index + 1) % (fractal.design_lines.len());
                fractal.design_lines[next_line_index].line[0] = new_pos;
            }
        }
    }
}

/// Handles the `NewLine` state: while the pointer is down, inserts a new line
/// ending at the pointer and switches to dragging its end handle.
///
/// Where the line starts depends on the [`LinesStyle`]:
///
/// - `Free`: at the pointer.
/// - `Tree`: at the base line's tip.
/// - `Loop`: at the start of the nearest non-base line, which the new line is inserted before.
pub fn start_new_line(
    ui: &egui::Ui,
    fractal_app: &mut FractalApp,
    cd_response: &Response,
    from_screen: RectTransform,
) {
    ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
    if cd_response.is_pointer_button_down_on() {
        let Some(screenpos) = cd_response.interact_pointer_pos() else {
            return;
        };
        let pos = from_screen * screenpos; // TODO rename
        let fractal = &fractal_app.fractals[fractal_app.fractal_index];
        let mut start_pos = pos;
        let mut new_line_index = fractal.design_lines.len();
        match fractal.lines_style {
            LinesStyle::Free => {}
            LinesStyle::Tree => {
                start_pos = fractal.design_lines[0].line[1];
            }
            LinesStyle::Loop => {
                let Some((line_index, _)) = closest_line(pos, &fractal.design_lines, f32::MAX, 1)
                else {
                    return;
                };
                new_line_index = line_index;
                start_pos = fractal.design_lines[line_index].line[0];
            }
        }
        let new_line = ReversibleLine {
            line: [start_pos, pos],
            reversed: false,
        };
        let design_lines = &mut fractal_app.fractals[fractal_app.fractal_index].design_lines;
        design_lines.insert(new_line_index, new_line);
        fractal_app.ui_state = UiState::DragHandles(new_line_index, LineHandles::SingleHandle(1));
    }
}

/// Reorders and flips all non-base lines into a closed loop, starting at the
/// base line's tip and ending at the base line's start.
///
/// Repeatedly picks the line handle closest to the current position, flipping
/// the line (and toggling `reversed`) if its end handle was the closest.
pub fn make_loop(fractal_app: &mut FractalApp) {
    let fractal = &mut fractal_app.fractals[fractal_app.fractal_index];
    let base = fractal.design_lines[0];
    let mut remaining_lines = fractal.design_lines.split_off(1);
    let mut new_dls: Vec<ReversibleLine> = Vec::with_capacity(remaining_lines.len());

    let mut current_pos = base.line[1];
    while !remaining_lines.is_empty() {
        match closest_handle(current_pos, &remaining_lines, f32::MAX) {
            None => {
                // TODO!! replace all over: closest => nearest
                log::warn!("A closest line should always be found here");
                break;
            }
            Some([line_index, handle_index]) => {
                let mut dl = remaining_lines.remove(line_index);
                if handle_index == 1 {
                    dl.line.swap(0, 1);
                    dl.reversed = !dl.reversed;
                }
                dl.line[0] = current_pos;
                new_dls.push(dl);

                current_pos = dl.line[1];
            }
        }
    }
    let new_len = new_dls.len();
    if new_len > 1 && new_dls[new_len - 1].line[0] == base.line[0] {
        // the last line would disappear NOTE: is it possible that other lines would disappear too? TODO!
        new_dls[new_len - 2].line[1] = new_dls[new_len - 1].line[1];
        new_dls[new_len - 1].line[0] = new_dls[new_len - 1].line[1];
    }
    if new_len > 0 {
        new_dls[new_len - 1].line[1] = base.line[0]; // close the loop
    }
    fractal.design_lines.extend(new_dls);
}

/// Reconnects the design lines after the [`LinesStyle`] changed.
///
/// - `Free`: nothing to do.
/// - `Tree`: attaches every non-base line to the base line's tip, flipping lines
///   whose end handle was closer.
/// - `Loop`: rebuilds the loop with [`make_loop`].
pub fn handle_line_style_change(fractal_app: &mut FractalApp) {
    let fractal = &mut fractal_app.fractals[fractal_app.fractal_index];
    match fractal.lines_style {
        LinesStyle::Free => {}
        LinesStyle::Tree => {
            let (base, not_base_lines) = fractal.design_lines.split_at_mut(1);
            let base_tip = base[0].line[1];
            for dl in not_base_lines {
                match closest_line_handle(base_tip, dl, f32::MAX) {
                    None => log::warn!("A closest line should always be found here"),
                    Some((handle, _)) => {
                        if handle == 1 {
                            dl.line.swap(0, 1);
                            dl.reversed = !dl.reversed;
                        }
                        dl.line[0] = base_tip;
                    }
                }
            }
        }
        LinesStyle::Loop => {
            make_loop(fractal_app);
        }
    }
}
