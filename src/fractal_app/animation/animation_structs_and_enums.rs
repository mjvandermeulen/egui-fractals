#[expect(unused_imports)]
use std::{f32::consts::LN_2, time::Duration};

use egui::{NumExt as _, Pos2, Vec2};
use serde::{Deserialize, Serialize};

use crate::fractal_app::animation::player_state::{PlayerState, ReverseMode};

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
    // IDEA: usize: zoom focus branch.
    pub ln_scale: f64, // the state; negative = zoomed out past the start // TODO ask Claude about the f64
    pub ln_scale_per_second: f32, // private, use the setter
    pub loop_cycle: usize, // the cycle that can be looped to give illusion of infinite animation.
    pub animation_zoom_style: AnimationZoomStyle,
    pub player_state: PlayerState,
}

impl Animation {
    fn loop_scale_reached(&self, animation_progress: Option<AnimationStepsProgress>) -> bool {
        let Some(p) = animation_progress else {
            return false;
        };
        p.elapsed_cycles >= self.loop_cycle as f64
    }

    /// Call once per frame with `ctx.input(|i| i.stable_dt)`.
    pub fn update(&mut self, dt: f32) {
        // Clamp so a stalled frame (window drag, background tab) doesn't cause a jump.
        let dt = f64::from(dt.at_most(0.1));
        let step = f64::from(self.ln_scale_per_second) * dt;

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
        animation_progress: Option<AnimationStepsProgress>,
    ) -> bool {
        self.player_state != PlayerState::PlayingReverseInfinite
            && (self.reversing_mode() != ReverseMode::Reverse
                || self.loop_scale_reached(animation_progress))
    }
    pub fn reverse_is_enabled(&self, animation_progress: Option<AnimationStepsProgress>) -> bool {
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

// pub struct PathStep {
//     ln_scale: f32, // total scale ("time" this step takes)
//     step_scale: f32,
//     step_rotation: f32,
//     step_translation: Vec2,

// }
#[derive(Debug, PartialEq, Clone, Copy)]
/// All fields: 1 unit == 1 cycle
pub struct AnimationStepsProgress {
    // pub elapsed_cycles: f64, // elapsed cycles, including the fractional part of the current cycle. TODO: check with Claude. Claude recommends f64 for this, because it can be large and we want to avoid rounding errors. The fractional part is the phase of the current cycle.
    // pub loop_repetitions: i128, // how many times the loop_cycle has been completed. // could be negative, scaling down.
    // pub elapsed_wrapped: f32, // If loop_cycle reached, this is loop_cycle plus phase. Otherwise it's elapsed_cycles.
    ln_scale: f64, // SAME AS animation.ln_scale
    phase: f32,
    current_step: usize,
    loop_step: usize, // The step to be repeated. Note: May be >= path length.
    // NOTE: if repeated_cycles is Some, you can reverse infinite :)
    repeated_loop_cycles: Option<usize>, // How many complete steps have een repeated. Some(0) when currently in the loop cycle????
                                         // If current_step > loop step then the repetition has started.
}

impl AnimationStepsProgress {
    pub fn new_from_cycle_scale(cycle_scale: f64, animation: &Animation) -> Self {
        let elapsed_cycles = animation.ln_scale / cycle_scale.ln();
        let phase: f32 = elapsed_cycles.rem_euclid(1.0) as f32; // NOTE: -4.3.fract = -0.3 which is wrong.
        let loop_cycle = animation.loop_cycle as f64;

        let loop_scale_reached = elapsed_cycles >= loop_cycle;

        if !loop_scale_reached && animation.reversing_mode() == ReverseMode::Reverse {
            Self {
                elapsed_cycles,
                loop_repetitions: 0,
                elapsed_wrapped: elapsed_cycles as f32,
            }
        } else {
            Self {
                elapsed_cycles,
                loop_repetitions: (elapsed_cycles.floor() - loop_cycle) as i128,
                elapsed_wrapped: loop_cycle as f32 + phase,
            }
        }
    }

    pub fn phase(&self) -> f32 {
        self.elapsed_cycles.rem_euclid(1.0) as f32
    }

    /// the loop cycle has been reached, animated and has at least been restarted once.
    /// don't confuse with `loop_cycle_reached`
    pub fn looping_started(&self) -> bool {
        self.elapsed_cycles > self.elapsed_wrapped as f64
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
