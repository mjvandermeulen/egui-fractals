use egui::{Pos2, Vec2, emath::RectTransform};
use serde::{Deserialize, Serialize};

use super::animation::animation_structs_and_enums::Animation;

#[derive(PartialEq, Eq)]

pub enum Show {
    Fractal,       // ShowFractal
    DesignTemp,    // ShowDesignPressed
    DesignToggled, // ShowDesignToggled
}

#[derive(PartialEq, Eq, Clone, Copy, Debug)]
pub enum UiState {
    Idle,
    SelectCustomZoomCenter,
    // IncorrectDrag, // TODO: implement when dragging nothing: Stay in state until draggin stops
    DragHandles(usize, LineHandles),
    NewLine,
    TrashLine,
    // HoverLine(usize), // used in multiple enum states here.
}

#[derive(PartialEq, Eq, Clone, Copy, Debug, Deserialize, Serialize)]
pub enum LinesStyle {
    Free,
    Tree,
    Loop,
}
#[derive(PartialEq, Eq, Debug, Clone, Copy)]
pub enum LineHandles {
    SingleHandle(usize), // 0: start handle, 1: end handle
    BothHandles,
}

#[derive(PartialEq, Eq, Debug, Clone, Copy, Deserialize, Serialize)]
pub struct ReversibleLine {
    pub line: [Pos2; 2],
    pub reversed: bool,
}

impl ReversibleLine {
    /// Finds the point on this line closest to `target`.
    ///
    /// Returns a tuple of:
    /// - the squared distance from `target` to the segment,
    /// - the closest point on the segment,
    /// - the parameter `t` in `[0, 1]` locating that point along the segment
    ///   (`0.0` is at self.line[0], `1.0` is at self.line[1]), ignoring the reversed flag,
    ///
    /// For a degenerate segment (zero length), self.line[0] is returned
    /// with `t = 0.5`.
    pub fn distance_sq_plus(&self, target: Pos2) -> (f32, Pos2, f32) {
        PointVectorSegment::from(self.line).distance_sq_plus(target)
    }
}
#[derive(PartialEq, Debug, Clone, Deserialize, Serialize)]
pub struct Fractal {
    pub name: String,
    pub mirror: bool,
    pub rainbow: bool,
    pub design_lines: Vec<ReversibleLine>,
    pub replace_line: bool,
    pub lines_style: LinesStyle,
    pub zoom: f32,
    pub center: Pos2,
    pub initiator_width_length_ratio: f32,
    pub fixed_final_line_width: f32,
    pub depth: usize,
    pub animation: Animation,
}

/// Line segment, determined by:
/// - start: Start point.
/// - delta: The vector that maps the start to the endpoint.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct PointVectorSegment {
    pub start: Pos2,
    pub delta: Vec2,
}

impl PointVectorSegment {
    #[must_use]
    pub fn from_local_reversible_line_to_global(
        ReversibleLine {
            line: [a, b],
            reversed,
        }: ReversibleLine,
        to_screen: RectTransform,
    ) -> Self {
        let [start, end] = if reversed { [b, a] } else { [a, b] };
        [to_screen * start, to_screen * end].into()
    }

    #[must_use]
    pub fn transform(&self, transformation: SegmentTransformation) -> Self {
        let start = self.start + transformation.start_rot_scale * self.delta;
        let delta: Vec2 = transformation.delta_rot_scale * self.delta;
        Self { start, delta }
    }
    pub fn transform_inverse(&self, transformation: SegmentTransformation) -> Self {
        let inverse_delta: Vec2 = transformation.delta_rot_scale.inverse() * self.delta;
        let start = self.start - transformation.start_rot_scale * inverse_delta; // Note: inverse_delta, not the old self.delta
        Self {
            start,
            delta: inverse_delta,
        }
    }

    #[must_use]
    pub fn line(&self) -> [Pos2; 2] {
        [self.start, self.start + self.delta]
    }
    #[must_use]
    pub fn length(&self) -> f32 {
        self.delta.length()
    }

    #[must_use]
    /// Finds the point on this segment closest to `target`.
    ///
    /// Returns a tuple of:
    /// - the squared distance from `target` to the segment,
    /// - the closest point on the segment,
    /// - the parameter `t` in `[0, 1]` locating that point along the segment
    ///   (`0.0` is the start, `1.0` is the end).
    ///
    /// For a degenerate segment (zero length), the start point is returned
    /// with `t = 0.5`.
    pub fn distance_sq_plus(&self, target: Pos2) -> (f32, Pos2, f32) {
        let len_sq = self.delta.length_sq();
        if len_sq == 0.0 {
            (self.start.distance(target), self.start, 0.5)
        } else {
            let t = ((target - self.start).dot(self.delta) / len_sq).clamp(0.0, 1.0);
            let closest = self.start + self.delta * t;
            (closest.distance_sq(target), closest, t)
        }
    }
}

impl From<[Pos2; 2]> for PointVectorSegment {
    fn from([start, end]: [Pos2; 2]) -> Self {
        Self {
            start,
            delta: end - start,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct SegmentTransformation {
    pub start_rot_scale: egui::emath::Rot2, // scaled rotation projection of the source PointVectorSegment start onto the target start
    pub delta_rot_scale: egui::emath::Rot2, // scaled rotation projection of the source delta onto the target delta
}

impl SegmentTransformation {
    #[must_use]
    pub fn from_point_vector_segments(
        base: &PointVectorSegment,
        design_line: PointVectorSegment,
        mirrored: bool,
    ) -> Self {
        let starts_delta: Vec2 = design_line.start - base.start;
        let mirror_sign: f32 = if mirrored { -1.0 } else { 1.0 };
        Self {
            start_rot_scale: starts_delta.length() / base.delta.length()
                * egui::emath::Rot2::from_angle(
                    mirror_sign * (starts_delta.angle() - base.delta.angle()),
                ),
            delta_rot_scale: design_line.delta.length() / base.delta.length()
                * egui::emath::Rot2::from_angle(
                    mirror_sign * (design_line.delta.angle() - base.delta.angle()),
                ),
        }
    }
}
