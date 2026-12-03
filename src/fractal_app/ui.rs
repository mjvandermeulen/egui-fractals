use egui::{NumExt as _, Rect, Response, emath::RectTransform};

use crate::fractal_app::structs_and_enums::ShowDesign;

use super::{
    FractalApp, UiState,
    animation::animation_structs_and_enums::AnimationZoomStyle,
    design_helpers::{
        closest_line, continue_dragging_line_handle, hovered_line_handle, make_loop, start_new_line,
    },
    structs_and_enums::LinesStyle,
    tools::max_depth_with_branches,
};
/// Snapshot of all keyboard state needed this frame, read in one `ui.input` call.
#[derive(Clone, Copy)]
struct Keys {
    n_down: bool,
    c_down: bool,
    t_down: bool,
    d_down: bool,
    d_pressed: bool,
    l_pressed: bool,
    up_pressed: bool,
    down_pressed: bool,
    shift_only: bool,
    ctrl: bool,
    alt: bool,
    /// The last all-digit text event this frame (a typed number key), if any.
    typed_number: Option<usize>,
}

impl Keys {
    fn read(ui: &egui::Ui) -> Self {
        ui.input(|i| Self {
            n_down: i.key_down(egui::Key::N),
            c_down: i.key_down(egui::Key::C),
            t_down: i.key_down(egui::Key::T),
            d_down: i.key_down(egui::Key::D),
            d_pressed: i.key_pressed(egui::Key::D),
            l_pressed: i.key_pressed(egui::Key::L),
            up_pressed: i.key_pressed(egui::Key::ArrowUp),
            down_pressed: i.key_pressed(egui::Key::ArrowDown),
            shift_only: i.modifiers.shift_only(),
            ctrl: i.modifiers.ctrl,
            alt: i.modifiers.alt,
            typed_number: i.events.iter().rev().find_map(|event| match event {
                egui::Event::Text(text)
                    if !text.is_empty() && text.chars().all(|c| c.is_ascii_digit()) =>
                {
                    text.parse().ok()
                }
                _ => None,
            }),
        })
    }
}

pub fn handle_keyboard_input(ui: &egui::Ui, fractal_app: &mut FractalApp) {
    let fractal = &mut fractal_app.fractals[fractal_app.fractal_index];
    let keys = Keys::read(ui);

    // https://github.com/emilk/egui/discussions/1464. fine tuned with gemini. Maarten.
    // Number keys and arrows only work while no text widget has focus.
    if ui.ctx().memory(egui::Memory::focused).is_none() {
        // NOPE: only calc max_depth once: right after the design phase
        let max_depth = max_depth_with_branches(
            super::MAX_PAINTED_LINE_COUNT,
            fractal.design_lines.len().saturating_sub(1),
            fractal.mirror,
            fractal.replace_line,
        );

        if let Some(number) = keys.typed_number {
            fractal.depth = match number {
                9 => max_depth,
                // NOTE: max_depth could be < 8, so you can't clamp(8, max_depth);
                8 => (max_depth / 2).at_least(8).at_most(max_depth),
                _ => number.at_most(max_depth),
            };
        }
        if keys.down_pressed {
            fractal.depth = fractal.depth.saturating_sub(1);
        }
        if keys.up_pressed {
            fractal.depth = (fractal.depth + 1).at_most(max_depth);
        }
    }

    fractal_app.show_design = match fractal_app.show_design {
        ShowDesign::Hide => match (keys.shift_only, keys.d_pressed) {
            (_, false) => ShowDesign::Hide,
            (true, true) => ShowDesign::ShowToggled,
            (false, true) => ShowDesign::ShowPressed,
        },
        ShowDesign::ShowPressed => {
            if keys.d_down {
                ShowDesign::ShowPressed
            } else {
                ShowDesign::Hide
            }
        }
        ShowDesign::ShowToggled => match (keys.shift_only, keys.d_pressed) {
            (_, false) => ShowDesign::ShowToggled,
            (true, true) => ShowDesign::Hide,
            (false, true) => ShowDesign::ShowPressed,
        },
    };

    // ui state: N, C and T are held keys; each state ends when its own key is released
    let custom_zoom_center_style = matches!(
        fractal.animation.animation_zoom_style,
        AnimationZoomStyle::CustomZoomCenter(_)
    );
    fractal_app.ui_state = match fractal_app.ui_state {
        UiState::Idle => {
            if keys.n_down {
                UiState::NewLine
            } else if custom_zoom_center_style && keys.c_down {
                UiState::SelectCustomZoomCenter
            } else if keys.t_down {
                UiState::TrashLine
            } else {
                UiState::Idle
            }
        }
        UiState::NewLine if !keys.n_down => UiState::Idle,
        UiState::SelectCustomZoomCenter if !keys.c_down => UiState::Idle,
        UiState::TrashLine if !keys.t_down => UiState::Idle,
        state => state,
    };

    // Shift+C cancel zoom center (consume: so no others can use it and Ctrl-Shift-c won't count)
    if let AnimationZoomStyle::CustomZoomCenter(center) =
        &mut fractal.animation.animation_zoom_style
        && ui.input_mut(|i| i.consume_key(egui::Modifiers::SHIFT, egui::Key::C))
    {
        *center = None;
    }

    // l (log a fractal dump)
    if keys.l_pressed {
        log::info!("Logging a dump of the current fractal:\n\n {fractal:#?}");
    }

    // fine tuning (big shout out to Claude)
    fractal_app.fine_tune = match (keys.ctrl, keys.alt) {
        (true, true) => 1000.0,
        (true, false) => 100.0,
        (false, true) => 10.0,
        (false, false) => 1.0,
    };
}

pub fn handle_mouse_input(
    ui: &egui::Ui,
    fractal_app: &mut FractalApp,
    to_screen: RectTransform,
    rect: Rect,
) {
    let id = ui.make_persistent_id("design_painter_interaction");
    let from_screen = to_screen.inverse();
    let click_and_drag_response = ui.interact(rect, id, egui::Sense::click_and_drag());

    let fractal = &mut fractal_app.fractals[fractal_app.fractal_index];

    ui.input(|input| {
        let zoom_delta = input.zoom_delta();
        if zoom_delta != 1.0 {
            // clippy pedantic complains and suggests an error margin, but that's not needed here. TODO: add an expect
            fractal.zoom *= zoom_delta;
            return;
        }
        for event in &input.events {
            if let egui::Event::MouseWheel { delta, .. } = event {
                fractal.center += from_screen.scale().x * (-1.0 * *delta);
                return;
            }
        }
    });

    match fractal_app.ui_state {
        UiState::Idle => {}
        UiState::SelectCustomZoomCenter => {
            if let AnimationZoomStyle::CustomZoomCenter(center) =
                &mut fractal.animation.animation_zoom_style
            {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);

                if let Some(pos) = ui.input(|i| {
                    i.pointer
                        .primary_down()
                        .then(|| i.pointer.interact_pos())
                        .flatten()
                }) {
                    *center = Some(from_screen * pos);
                }
                return; // Needed?
            }
        }
        UiState::DragHandles(line, handles) => {
            if click_and_drag_response.is_pointer_button_down_on() {
                continue_dragging_line_handle(
                    fractal_app,
                    from_screen,
                    to_screen,
                    &click_and_drag_response,
                    line,
                    &handles,
                );
                return; // Needed?
            } else {
                fractal_app.ui_state = UiState::Idle; // TODO: Is this ugly, within this match?
            }
        }
        UiState::NewLine => {
            start_new_line(ui, fractal_app, &click_and_drag_response, from_screen);
            return; // Needed?
        }
        UiState::TrashLine => {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab); // TODO: move down to the UiState match
        }
    }

    // TODO: only hover response from here:
    let hov_response = ui.interact(rect, id, egui::Sense::hover());
    handle_hovered_line_mouse_input(
        fractal_app,
        &hov_response,
        from_screen,
        &click_and_drag_response,
    );
}

pub fn handle_hovered_line_mouse_input(
    fractal_app: &mut FractalApp,
    hov_response: &Response,
    from_screen: RectTransform,
    click_and_drag_response: &Response,
) {
    let Some(hover_pos) = hov_response.hover_pos() else {
        return;
    };
    let local_hover_pos = from_screen * hover_pos;

    // LEARN let ... else
    //   - always needs a return
    //   - avoids heavy indentation by returning instead of skipping over an indented block
    let Some((hover_line_index, t)) = closest_line(
        local_hover_pos,
        &fractal_app.fractals[fractal_app.fractal_index].design_lines,
        0.1,
        0,
    ) else {
        fractal_app.hovered_line = None;
        return;
    };

    let fractal = &mut fractal_app.fractals[fractal_app.fractal_index];

    fractal_app.hovered_line = Some(hover_line_index);

    if click_and_drag_response.is_pointer_button_down_on() {
        // is_pointer_down vs dragged: see tool tip on `dragged`. We don't want a delay.
        if fractal_app.ui_state == UiState::Idle
        // this has to be the case, see above logic
        // && let Some(screenpos) = click_and_drag_response.interact_pointer_pos() CLEAN
        {
            fractal_app.ui_state = UiState::DragHandles(hover_line_index, hovered_line_handle(t));
        }
    } else if click_and_drag_response.double_clicked() {
        if fractal_app.ui_state == UiState::TrashLine {
            if hover_line_index != 0 {
                fractal.design_lines.remove(hover_line_index);
                if fractal.lines_style == LinesStyle::Loop {
                    make_loop(fractal_app);
                }
            } else {
                log::info!("can't remove the base line (index == 0)");
            }
        } else {
            let design_line = &mut fractal.design_lines[hover_line_index];
            design_line.reversed = !design_line.reversed;
        }
    }
}
