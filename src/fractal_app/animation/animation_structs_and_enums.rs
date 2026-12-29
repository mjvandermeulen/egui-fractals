#[expect(unused_imports)]
use std::{f32::consts::LN_2, time::Duration};

use egui::{NumExt as _, Pos2};
use serde::{Deserialize, Serialize};

use crate::fractal_app::{
    animation::player_state::{PlayerState, ReverseMode},
    structs_and_enums::PointVectorSegment,
};

#[derive(Debug, PartialEq, Eq, Clone, Copy, Serialize, Deserialize)]
pub enum AnimationZoomStyle {
    Zoom,                           // zoom without rotation
    CustomZoomCenter(Option<Pos2>), // zoom with custom zoom center, no rotation. when selecting, the center still needs to be set: No: it will be (0,0).
    ChildToParent, // rotate and scale (spiral identity) child branch to parent branch (segment)
}

//
// the boundary between left and right:        scale = loop_cycle_scale
//                                                   |
//             ┌────────────────────────────────────┐┌────────────────────────────────────┐
//             │ 0.0 <= scale < loop_cycle_scale    ││ scale >= loop_cycle_scale          │
//             │◄─ play reverse ────────────────────││◄─ play reverse ────────────────────│
//             │── play ───────────────────────────►││── play ───────────────────────────►│
//             └────────────────────────────────────┘│                                    │
//                                                   │------------------------------------│
// ┌────────────────────────────────────────────────┐│                                    │
// │ scale < loop_cycle_scale                       ││ scale >= loop_cycle_scale          │
// │◄─ play infinite reverse ───────────────────────││◄─ play infinite reverse ───────────│
// │── play ───────────────────────────────────────►││── play ───────────────────────────►│
// └────────────────────────────────────────────────┘└────────────────────────────────────┘
//
//
#[derive(PartialEq, Clone, Debug, Serialize, Deserialize)]
pub struct Animation {
    pub ln_scale: f32, // the state; negative = zoomed out past the start // TODO!!! ask Claude about the need for this to be f64.
    pub ln_scale_per_second: f32, // private, use the setter (TODO: private???)
    pub ln_loop_scale: f32, // start looping (wrapping) after zooming to this scale
    pub path: Vec<usize>,
    pub animation_zoom_style: AnimationZoomStyle,
    pub player_state: PlayerState,
}

impl Animation {
    fn loop_scale_reached(&self, animation_progress: Option<AnimationProgress>) -> bool {
        let Some(p) = animation_progress else {
            return false;
        };
        p.elapsed_cycles >= self.ln_loop_scale
    }

    /// Call once per frame with `ctx.input(|i| i.stable_dt)` (in seconds)
    pub fn update(&mut self, dt: f32) {
        // Clamp so a stalled frame (window drag, background tab) doesn't cause a jump.
        let dt = dt.at_most(0.1);
        let step = self.ln_scale_per_second * dt;

        match self.player_state {
            PlayerState::PlayingForward(_) => self.ln_scale += step,
            PlayerState::PlayingReverse => {
                self.ln_scale -= step;
                if self.ln_scale <= 0.0 {
                    self.stop();
                }
            }
            PlayerState::PlayingReverseInfinite => {
                self.ln_scale -= step;
            }
            PlayerState::Paused(_) => {}
        }
    }

    // TODO: small BUG:
    // It is "possible" to pause at `ln_scale` of 0.0 in ReverseMode::ReverseInfinite mode...
    pub fn reversing_mode(&self) -> ReverseMode {
        match self.player_state {
            PlayerState::Paused(_) if self.ln_scale == 0.0 => ReverseMode::Reverse,
            PlayerState::Paused(reversing_mode) | PlayerState::PlayingForward(reversing_mode) => {
                reversing_mode
            }
            PlayerState::PlayingReverseInfinite => ReverseMode::ReverseInfinite,
            PlayerState::PlayingReverse => ReverseMode::Reverse,
        }
    }

    // --- player state getters ---
    /// Returns `true` if playing in any direction.
    pub fn not_paused_or_stopped(&self) -> bool {
        !matches!(self.player_state, PlayerState::Paused(_))
    }
    pub fn is_playing_forward(&self) -> bool {
        matches!(self.player_state, PlayerState::PlayingForward(_))
    }
    #[expect(unused)] // maybe needed later, to highlight button
    pub fn is_paused(&self) -> bool {
        matches!(self.player_state, PlayerState::Paused(_) if self.ln_scale != 0.0)
    }
    pub fn is_stopped(&self) -> bool {
        matches!(self.player_state, PlayerState::Paused(_) if self.ln_scale == 0.0)
    }

    // --- handle button input ---
    pub fn play(&mut self) {
        self.player_state = PlayerState::PlayingForward(self.reversing_mode());
    }
    pub fn play_reverse(&mut self) {
        // Nothing to rewind at the start.
        if self.ln_scale > 0.0 {
            self.player_state = PlayerState::PlayingReverse;
        } else {
            log::warn!("play_reverse should not be reachable when ln_scale <= 0.0");
            self.stop();
        }
    }
    pub fn play_reverse_infinite(&mut self) {
        self.player_state = PlayerState::PlayingReverseInfinite;
    }
    pub fn pause(&mut self) {
        self.player_state = PlayerState::Paused(self.reversing_mode());
    }
    pub fn stop(&mut self) {
        self.ln_scale = 0.0;
        self.player_state = PlayerState::Paused(ReverseMode::Reverse);
    }

    // --- button enabled helpers ---
    pub fn reverse_infinite_is_enabled(
        &self,
        animation_progress: Option<AnimationProgress>,
    ) -> bool {
        self.player_state != PlayerState::PlayingReverseInfinite
            && (self.reversing_mode() != ReverseMode::Reverse
                || self.loop_scale_reached(animation_progress))
    }
    pub fn reverse_is_enabled(&self, animation_progress: Option<AnimationProgress>) -> bool {
        self.player_state != PlayerState::PlayingReverse
            && (self.reversing_mode() != ReverseMode::ReverseInfinite
                || self.loop_scale_reached(animation_progress))
            && self.ln_scale > 0.0
    }
    pub fn pause_is_enabled(&self) -> bool {
        self.not_paused_or_stopped()
    }
    pub fn play_forward_is_enabled(&self) -> bool {
        !self.is_playing_forward()
    }
    pub fn stop_is_enabled(&self) -> bool {
        !self.is_stopped()
    }
}
#[derive(Debug, PartialEq, Clone, Copy)]
/// All fields: 1 unit == 1 cycle
pub struct AnimationProgress {
    pub elapsed_cycles: f32, // elapsed cycles, including the fractional part of the current cycle. TODO: check with Claude. Claude recommends f64 for this, because it can be large and we want to avoid rounding errors. The fractional part is the phase of the current cycle.
    pub loop_repetitions: i128, // how many times the loop_cycle has been completed. // could be negative, scaling down.
    pub elapsed_wrapped: f32, // If loop_cycle reached, this is loop_cycle plus phase. Otherwise it's elapsed_cycles.
    pub step_adjustment: i32,
}

impl AnimationProgress {
    // add `step_phase`: usize
    //   The ln_loop_scale falls in the loop cycle
    //   The loop_cycle starts "too early" and the trunk needs to be moved out of the view step_phase steps.
    //   Far into the loop the trunk is too far out and needs to be moved step_phase steps back
    //   When the ln_scale is in the current step_phase: no change it is needed.
    pub fn new_from_path(segments: &[PointVectorSegment], animation: &Animation) -> Self {
        let path_len = animation.path.len();
        let cycle_scale = segments[0].length() / segments[1].length();
        let ln_cycle_scale = cycle_scale.ln();
        let loop_cycle = animation.ln_loop_scale.div_euclid(ln_cycle_scale);
        let ln_lc_phase = animation.ln_loop_scale.rem_euclid(ln_cycle_scale) / ln_cycle_scale;
        #[expect(clippy::cast_possible_wrap)]
        let loop_scale_step = ((ln_lc_phase * path_len as f32) as i32).at_most(path_len as i32 - 1);

        let elapsed_cycles = animation.ln_scale / ln_cycle_scale;
        let phase = elapsed_cycles.rem_euclid(1.0); // NOTE: -4.3.fract = -0.3 which is wrong.

        #[expect(clippy::cast_possible_wrap)]
        let current_scale_step = ((phase * path_len as f32) as i32).at_most(path_len as i32 - 1);

        // if scale_step is bigger than cycle_scale_step: good, positive
        let step_adjustment: i32 = current_scale_step - loop_scale_step - 1;
        // TODO! BUGGY if the generator is larger than the initiator.
        let loop_scale_reached = elapsed_cycles >= loop_cycle;
        if !loop_scale_reached && animation.reversing_mode() == ReverseMode::Reverse {
            Self {
                elapsed_cycles,
                loop_repetitions: 0,
                elapsed_wrapped: elapsed_cycles,
                step_adjustment,
            }
        } else {
            Self {
                elapsed_cycles,
                loop_repetitions: (elapsed_cycles.floor() - loop_cycle) as i128,
                elapsed_wrapped: loop_cycle + phase,
                step_adjustment,
            }
        }
    }

    pub fn phase(&self) -> f32 {
        self.elapsed_cycles.rem_euclid(1.0)
    }

    /// the loop cycle has been reached, animated and has at least been restarted once.
    /// don't confuse with `loop_cycle_reached`
    pub fn looping_started(&self) -> bool {
        self.elapsed_cycles > self.elapsed_wrapped
    }
}
#[derive(PartialEq, Eq)]
pub struct Triangle {
    pub a: Pos2,
    pub b: Pos2,
    pub c: Pos2,
}

impl Triangle {
    pub fn new(a: Pos2, b: Pos2, c: Pos2) -> Self {
        Self { a, b, c }
    }
}
