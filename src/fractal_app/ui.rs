use egui::{NumExt as _, Rect, Response, emath::RectTransform};

use crate::fractal_app::structs_and_enums::ShowDesign;

use super::{
    FractalApp, UiState,
    animation::animation_structs_and_enums::AnimationZoomStyle,
    design_helpers::{
        closest_line, drag_line_handle, hovered_line_handle, make_loop, start_new_line,
    },
    structs_and_enums::LinesStyle,
    tools::max_depth_with_branches,
};
/// Snapshot of all keyboard state needed this frame, read in one `ui.input` call.
#[derive(Clone, Copy)]
struct Keys {
    n_down: bool,
    c_down: bool,
    c_pressed: bool,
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
            c_pressed: i.key_pressed(egui::Key::C),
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

    // Shift+C cancels the custom zoom center
    if keys.shift_only
        && keys.c_pressed
        && let AnimationZoomStyle::CustomZoomCenter(center) =
            &mut fractal.animation.animation_zoom_style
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

    let hov_response = ui.interact(rect, id, egui::Sense::hover());
    // LEFT OFF HERE: use new NearestSegment
    let hover = read_hover(fractal_app, &hov_response, from_screen);

    match fractal_app.ui_state {
        UiState::Idle => {
            if let Some((line, t)) = hover {
                if click_and_drag_response.drag_started()
                    && let Some(origin) = ui.input(|i| i.pointer.press_origin())
                    && let Some(current) = click_and_drag_response.interact_pointer_pos()
                {
                    let handles = hovered_line_handle(t);
                    fractal_app.ui_state = UiState::DragHandles(line, handles);
                    drag_line_handle(
                        fractal_app,
                        from_screen.scale() * ((current - origin) / fractal_app.fine_tune),
                        line,
                        &handles,
                    );
                } else if click_and_drag_response.double_clicked() {
                    reverse_line(fractal_app, line);
                }
            }
        }
        UiState::SelectCustomZoomCenter => {
            let fractal = &mut fractal_app.fractals[fractal_app.fractal_index];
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
            }
        }
        UiState::DragHandles(line, handles) => {
            if click_and_drag_response.dragged() {
                drag_line_handle(
                    fractal_app,
                    from_screen.scale()
                        * (click_and_drag_response.drag_delta() / fractal_app.fine_tune),
                    line,
                    &handles,
                );
            } else {
                fractal_app.ui_state = UiState::Idle;
            }
        }
        UiState::NewLine => {
            start_new_line(ui, fractal_app, &click_and_drag_response, from_screen);
        }
        UiState::TrashLine => {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            if let Some((line, _)) = hover
                && click_and_drag_response.double_clicked()
            {
                delete_line(fractal_app, line);
            }
        }
    }
}

/// Read-only: updates `hovered_line` and returns the hit (index, t) if any.
fn read_hover(
    fractal_app: &mut FractalApp,
    hov_response: &Response,
    from_screen: RectTransform,
) -> Option<(usize, f32)> {
    let hit = hov_response.hover_pos().and_then(|pos| {
        closest_line(
            from_screen * pos,
            &fractal_app.fractals[fractal_app.fractal_index].design_lines,
            0.1,
            0,
        )
    });
    fractal_app.hovered_line = hit.map(|(index, _)| index);
    hit
}

fn delete_line(fractal_app: &mut FractalApp, index: usize) {
    if index == 0 {
        log::info!("can't remove the base line (index == 0)");
        return;
    }
    let fractal = &mut fractal_app.fractals[fractal_app.fractal_index];
    fractal.design_lines.remove(index);
    if fractal.lines_style == LinesStyle::Loop {
        make_loop(fractal_app);
    }
}

fn reverse_line(fractal_app: &mut FractalApp, index: usize) {
    let fractal = &mut fractal_app.fractals[fractal_app.fractal_index];
    let line = &mut fractal.design_lines[index];
    line.reversed = !line.reversed;
}
