use std::f32::consts::{PI, TAU};
use std::thread;
use std::time::Instant;

use amane::{
    Canvas, Center, Color, Column, Full, Image, Lock, Padding, Path, Pointer, Rectangle, Row,
    Service, Shadow, Shape, Stack, Start, Text, TextInput, Weight, Widget, children, shapes,
};

use super::curtain;
use crate::fonts;
use crate::motion::{self, DEFAULT_SPATIAL, FAST_SPATIAL};
use crate::profile::Profile;
use crate::theme::{self, Theme};

pub const HEIGHT: f32 = 296.0;

const CARD_WIDTH: f32 = 396.0;
const CARD_RADIUS: f32 = 26.0;

const FIELD_WIDTH: f32 = 340.0;
const FIELD_HEIGHT: f32 = 48.0;
const INPUT_WIDTH: f32 = 205.0;

const AVATAR: f32 = 80.0;
const AVATAR_RING: f32 = 88.0;

// workspace-indicator-style pill sensor geometry (fits cleanly inside INPUT_WIDTH)
const MAX_SLOTS: usize = 8;
const SLOT: f32 = 16.0;
const SLOT_GAP: f32 = 4.0;
const STRIP_HEIGHT: f32 = 24.0;
const STRIP_PADDING: f32 = 4.0;

const PULSE_SECONDS: f32 = 0.24;
const SHAKE_SECONDS: f32 = 0.45;

const AVATAR_ICON: &str = "\u{f0004}";
const ARCH_ICON: &str = "\u{f08c7}";
const LOCK_ICON: &str = "\u{f033e}";
const CHECKING_ICON: &str = "\u{f033f}";
const SUBMIT_ICON: &str = "\u{f0054}";
const EYE_SHOW_ICON: &str = "\u{f0208}";
const EYE_OFF_ICON: &str = "\u{f0209}";
const ALERT_ICON: &str = "\u{f0028}";

// the text input's name, which keeps what was typed between redraws
const INPUT: &str = "lock-password";

const WHITE: Color = Color::rgb(0xf7, 0xf8, 0xfa);
const MUTED: Color = Color::rgba(0xff, 0xff, 0xff, 0xa8);
const PLACEHOLDER: Color = Color::rgba(0xff, 0xff, 0xff, 0x78);
const CARD_FILL: Color = Color::rgba(0x10, 0x13, 0x18, 0xc8);
const FIELD_FILL: Color = Color::rgba(0x19, 0x1d, 0x24, 0xd8);
const SUBTLE_BTN: Color = Color::rgba(0xff, 0xff, 0xff, 0x12);
const CARD_SHADOW: Color = Color::rgba(0x00, 0x00, 0x00, 0x78);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PowerAction {
    Sleep,
    Reboot,
    Poweroff,
}

// tracks lock interaction, reveal toggle, typing juice, and error shake state
#[derive(Default)]
pub struct Typing {
    pub typing: bool,
    pub opened: bool,
    pub reveal: bool,
    pub show_error: bool,
    pub failed_attempts: u32,
    pub typed_seq: u64,
    pub text: String,
    pub power_confirm: Option<PowerAction>,
    pub pulse_at: Option<Instant>,
    pub shake_at: Option<Instant>,
}

impl Service for Typing {
    fn new() -> Self {
        Self::default()
    }

    // it only changes through input and PAM completion
    fn listen() {}
}

pub fn open() {
    let mut state = Typing::write();
    state.opened = true;
    state.power_confirm = None;
}

pub fn dismiss() {
    let mut state = Typing::write();

    if state.power_confirm.is_some() {
        state.power_confirm = None;
        return;
    }

    state.typing = false;
    state.opened = false;
    state.reveal = false;
    state.show_error = false;
    state.text.clear();
    state.pulse_at = None;
    state.shake_at = None;
    drop(state);

    TextInput::set_text(INPUT, "");
}

pub fn reset() {
    let mut state = Typing::write();
    *state = Typing::default();
    drop(state);

    TextInput::set_text(INPUT, "");
}

pub fn on_failed() {
    let mut state = Typing::write();
    state.failed_attempts = state.failed_attempts.saturating_add(1);
    state.show_error = true;
    state.opened = true;
    state.reveal = false;
    state.typing = false;
    state.text.clear();
    state.shake_at = Some(Instant::now());
}

pub fn toggle_reveal() {
    let mut state = Typing::write();
    state.reveal = !state.reveal;
    state.opened = true;
}

pub fn trigger_power(action: PowerAction) {
    let confirmed = {
        let mut state = Typing::write();
        if state.power_confirm == Some(action) {
            state.power_confirm = None;
            true
        } else {
            state.power_confirm = Some(action);
            false
        }
    };

    if confirmed {
        let command = match action {
            PowerAction::Sleep => "systemctl suspend",
            PowerAction::Reboot => "systemctl reboot",
            PowerAction::Poweroff => "systemctl poweroff",
        };
        amane::spawn(command);
    }
}

// damped horizontal shake on wrong password; stops requesting frames once settled
pub fn shake_offset() -> f32 {
    if motion::reduced() {
        return 0.0;
    }

    let Some(started) = Typing::read().shake_at else {
        return 0.0;
    };

    let elapsed = started.elapsed().as_secs_f32() * motion::speed();
    let progress = elapsed / SHAKE_SECONDS;

    if progress >= 1.0 {
        return 0.0;
    }

    amane::request_frame();

    16.0 * (-5.2 * progress).exp() * (progress * 4.0 * TAU).sin()
}

// brief tactile 0 -> 1 -> 0 bell on each keystroke; zero frames once idle
fn key_pulse(started: Option<Instant>) -> f32 {
    if motion::reduced() {
        return 0.0;
    }

    let Some(started) = started else {
        return 0.0;
    };

    let elapsed = started.elapsed().as_secs_f32() * motion::speed();
    let progress = elapsed / PULSE_SECONDS;

    if progress >= 1.0 {
        return 0.0;
    }

    amane::request_frame();

    (progress * PI).sin()
}

// frosted dark glass card holding avatar, identity, password pill, and PAM status
pub fn view(lock: &Lock, dark: &Theme) -> Rectangle {
    let profile = Profile::read();
    let state = Typing::read();

    let show_error = state.show_error && !lock.checking();
    let attempts = state.failed_attempts;
    let reveal = state.reveal;
    let char_count = state.text.chars().count();
    let typed_seq = state.typed_seq;
    let pulse = key_pulse(state.pulse_at);
    drop(state);

    let active_accent = if show_error {
        dark.danger
    } else {
        theme::mix(dark.accent, WHITE, 0.30 * pulse)
    };

    let card_border = if show_error {
        theme::with_opacity(dark.danger, 0.78)
    } else {
        theme::with_opacity(active_accent, 0.35 + 0.30 * pulse)
    };

    let name = Text::new(profile.name())
        .size(18.0)
        .font(fonts::BODY)
        .weight(Weight::SemiBold)
        .color(WHITE);

    let subtitle = Row::new(children![
        Text::new(ARCH_ICON)
            .size(12.5)
            .font(fonts::NERD)
            .tight()
            .color(dark.accent),
        Text::new("Arch Linux")
            .size(12.0)
            .font(fonts::BODY)
            .color(MUTED),
    ])
    .gap(6.0)
    .align(Center);

    let identity = Column::new(children![name, subtitle])
        .gap(3.0)
        .align(Center);

    let content = Column::new(children![
        avatar(&profile, active_accent, 2.0 + 0.8 * pulse),
        identity,
        field(lock, dark, show_error, reveal, char_count, typed_seq, pulse),
        status_row(lock, dark, show_error, attempts),
    ])
    .gap(12.0)
    .align(Center);

    Rectangle::new()
        .width(CARD_WIDTH)
        .height(HEIGHT)
        .radius(CARD_RADIUS)
        .fill(CARD_FILL)
        .border(1.0 + 0.5 * pulse, card_border)
        .shadow(Shadow::drop(CARD_SHADOW).blur(28.0).offset(0.0, 12.0))
        .padding(Padding {
            top: 22.0,
            right: 24.0,
            bottom: 18.0,
            left: 24.0,
        })
        .align_child(Center, Center)
        .child(content)
}

// circular profile picture framed inside a reactive accent ring
fn avatar(profile: &Profile, ring_color: Color, ring_thickness: f32) -> Rectangle {
    let inner = Rectangle::new()
        .width(AVATAR)
        .height(AVATAR)
        .radius(AVATAR / 2.0)
        .fill(Color::rgba(0, 0, 0, 0x55))
        .clip();

    let photo = if let Some(picture) = profile.picture() {
        if Image::loaded(picture) {
            let pixels = AVATAR as u32 * 2;
            inner.fill(Image::cover(picture).thumbnail(pixels, pixels))
        } else {
            avatar_fallback(inner)
        }
    } else {
        avatar_fallback(inner)
    };

    Rectangle::new()
        .width(AVATAR_RING)
        .height(AVATAR_RING)
        .radius(AVATAR_RING / 2.0)
        .fill(Color::rgba(0x0c, 0x0e, 0x12, 0x90))
        .border(ring_thickness, ring_color)
        .align_child(Center, Center)
        .child(photo)
}

fn avatar_fallback(circle: Rectangle) -> Rectangle {
    circle.align_child(Center, Center).child(
        Text::new(AVATAR_ICON)
            .size(36.0)
            .font(fonts::NERD)
            .tight()
            .color(WHITE),
    )
}

fn field(
    lock: &Lock,
    dark: &Theme,
    show_error: bool,
    reveal: bool,
    char_count: usize,
    typed_seq: u64,
    pulse: f32,
) -> Rectangle {
    let placeholder = if lock.checking() {
        "Authenticating…"
    } else {
        "Password"
    };

    let lead_icon = if lock.checking() {
        CHECKING_ICON
    } else {
        LOCK_ICON
    };

    let highlight = if show_error {
        dark.danger
    } else {
        theme::mix(dark.accent, WHITE, 0.35 * pulse)
    };

    let border_color = if show_error {
        dark.danger
    } else {
        theme::with_opacity(highlight, 0.85 + 0.15 * pulse)
    };

    let icon = Rectangle::new()
        .width(20.0)
        .height(FIELD_HEIGHT)
        .align_child(Center, Center)
        .child(
            Text::new(lead_icon)
                .size(15.0)
                .font(fonts::NERD)
                .tight()
                .color(highlight),
        );

    // focused input stays mounted at all times; transparent when the pill sensor covers it
    let input_color = if reveal { WHITE } else { Color::TRANSPARENT };

    let input = TextInput::new(INPUT)
        .width(INPUT_WIDTH)
        .size(14.5)
        .color(input_color)
        .placeholder(if reveal { placeholder } else { "" })
        .focused()
        .on_change(|text| {
            let mut state = Typing::write();
            let non_empty = !text.is_empty();
            state.typing = non_empty;
            if non_empty {
                state.opened = true;
                state.show_error = false;
            }
            state.text = text;
            state.typed_seq = state.typed_seq.wrapping_add(1);
            state.pulse_at = Some(Instant::now());
            state.power_confirm = None;
        })
        .on_submit(submit);

    let center_box = if reveal {
        Rectangle::new()
            .width(INPUT_WIDTH)
            .height(FIELD_HEIGHT)
            .align_child(Start, Center)
            .child(input)
    } else {
        let visual = pill_sensor(
            char_count,
            typed_seq,
            pulse,
            placeholder,
            lock.checking(),
            show_error,
            dark,
        );

        Rectangle::new()
            .width(INPUT_WIDTH)
            .height(FIELD_HEIGHT)
            .align_child(Start, Center)
            .child(
                Stack::new(children![
                    Rectangle::new()
                        .width(INPUT_WIDTH)
                        .height(FIELD_HEIGHT)
                        .align_child(Start, Center)
                        .child(input),
                    Rectangle::new()
                        .width(INPUT_WIDTH)
                        .height(FIELD_HEIGHT)
                        .align_child(Start, Center)
                        .child(visual),
                ])
                .width(INPUT_WIDTH)
                .height(FIELD_HEIGHT),
            )
    };

    let eye_icon = if reveal { EYE_OFF_ICON } else { EYE_SHOW_ICON };
    let eye_btn = Rectangle::new()
        .width(30.0)
        .height(30.0)
        .radius(Full)
        .fill(if reveal {
            theme::with_opacity(dark.accent, 0.24)
        } else {
            SUBTLE_BTN
        })
        .cursor(Pointer)
        .on_click(|_| toggle_reveal())
        .align_child(Center, Center)
        .child(
            Text::new(eye_icon)
                .size(14.0)
                .font(fonts::NERD)
                .tight()
                .color(if reveal { dark.accent } else { MUTED }),
        );

    let submit_btn = Rectangle::new()
        .width(34.0)
        .height(34.0)
        .radius(Full)
        .fill(if show_error { dark.danger } else { dark.accent })
        .cursor(Pointer)
        .on_click(|_| {
            let password = Typing::read().text.clone();
            submit(password);
        })
        .align_child(Center, Center)
        .child(
            Text::new(SUBMIT_ICON)
                .size(15.0)
                .font(fonts::NERD)
                .tight()
                .color(dark.on_accent),
        );

    Rectangle::new()
        .width(FIELD_WIDTH)
        .height(FIELD_HEIGHT)
        .radius(15.0)
        .fill(FIELD_FILL)
        .border(1.5 + 0.7 * pulse, border_color)
        .padding(Padding {
            top: 0.0,
            right: 7.0,
            bottom: 0.0,
            left: 14.0,
        })
        .align_child(Start, Center)
        .child(
            Row::new(children![icon, center_box, eye_btn, submit_btn])
                .gap(8.0)
                .align(Center),
        )
}

// workspace-indicator-style pill strip: dots for typed chars + gliding spinning star on the newest slot
fn pill_sensor(
    char_count: usize,
    typed_seq: u64,
    pulse: f32,
    placeholder: &str,
    checking: bool,
    show_error: bool,
    dark: &Theme,
) -> Rectangle {
    if char_count == 0 {
        return Rectangle::new()
            .width(INPUT_WIDTH)
            .height(STRIP_HEIGHT)
            .align_child(Start, Center)
            .child(
                Text::new(placeholder)
                    .size(14.5)
                    .font(fonts::BODY)
                    .color(if checking { dark.accent } else { PLACEHOLDER }),
            );
    }

    let shown_slots = char_count.min(MAX_SLOTS);
    let extra = char_count.saturating_sub(MAX_SLOTS);
    let active_index = shown_slots - 1;

    let target_inner =
        shown_slots as f32 * SLOT + (shown_slots.saturating_sub(1)) as f32 * SLOT_GAP;
    let target_strip = target_inner + STRIP_PADDING * 2.0;

    let strip_w = motion::follow("lock:pill-w", target_strip, FAST_SPATIAL);
    let highlight_x = motion::follow(
        "lock:pill-x",
        active_index as f32 * (SLOT + SLOT_GAP),
        FAST_SPATIAL,
    );
    let rotation = motion::follow(
        "lock:pill-rot",
        (typed_seq % 4096) as f32 * 90.0,
        DEFAULT_SPATIAL,
    );

    let mut dots: Vec<Box<dyn Widget>> = Vec::with_capacity(shown_slots);

    for idx in 0..shown_slots {
        let dot_color = if idx == active_index {
            Color::TRANSPARENT
        } else {
            theme::with_opacity(dark.text, 0.58)
        };

        let cell = Rectangle::new()
            .width(SLOT)
            .height(SLOT)
            .align_child(Center, Center)
            .child(
                Rectangle::new()
                    .width(6.5)
                    .height(6.5)
                    .radius(Full)
                    .fill(dot_color),
            );

        dots.push(Box::new(cell));
    }

    let star_bg = if show_error { dark.danger } else { dark.accent };

    let active_badge = Rectangle::new()
        .width(SLOT)
        .height(SLOT)
        .radius(Full)
        .fill(star_bg)
        .scale(1.0 + 0.14 * pulse)
        .translate(highlight_x, 0.0)
        .align_child(Center, Center)
        .child(star_shape(SLOT, rotation, dark.on_accent));

    let layers = Stack::new(vec![
        Box::new(Row::new(dots).gap(SLOT_GAP).align(Center)),
        Box::new(active_badge),
    ]);

    let capsule = Rectangle::new()
        .width(strip_w.max(SLOT + STRIP_PADDING * 2.0))
        .height(STRIP_HEIGHT)
        .radius(Full)
        .fill(theme::with_opacity(dark.selected_surface, 0.94))
        .border(1.0, theme::with_opacity(dark.accent, 0.25))
        .padding(Padding {
            top: 0.0,
            right: STRIP_PADDING,
            bottom: 0.0,
            left: STRIP_PADDING,
        })
        .clip()
        .align_child(Start, Center)
        .child(layers);

    if extra == 0 {
        return capsule;
    }

    let overflow = Rectangle::new()
        .width(28.0)
        .height(20.0)
        .radius(Full)
        .fill(theme::with_opacity(dark.accent, 0.22))
        .align_child(Center, Center)
        .child(
            Text::new(format!("+{extra}"))
                .size(10.5)
                .font(fonts::BODY)
                .weight(Weight::SemiBold)
                .color(dark.accent),
        );

    Rectangle::new()
        .width(INPUT_WIDTH)
        .height(STRIP_HEIGHT)
        .align_child(Start, Center)
        .child(
            Row::new(children![capsule, overflow])
                .gap(6.0)
                .align(Center),
        )
}

// scalable four-point vector star matching Kazeha's workspace indicator
fn star_shape(size: f32, degrees: f32, color: Color) -> Canvas {
    let middle = size / 2.0;
    let tip = size * 0.34;
    let waist = size * 0.055;
    let turn = degrees.to_radians();

    let point = |angle: f32, distance: f32| {
        let angle = angle.to_radians() + turn;
        let x = middle + distance * angle.sin();
        let y = middle - distance * angle.cos();
        (x, y)
    };

    let (start_x, start_y) = point(0.0, tip);
    let mut star = Path::new().move_to(start_x, start_y);

    for idx in 1..=4 {
        let angle = idx as f32 * 90.0;
        let (hx, hy) = point(angle - 45.0, waist);
        let (tx, ty) = point(angle, tip);
        star = star.quad_to(hx, hy, tx, ty);
    }

    Canvas::new()
        .width(size)
        .height(size)
        .shapes(shapes![star.close().fill(color)])
}

fn status_row(lock: &Lock, dark: &Theme, show_error: bool, attempts: u32) -> Rectangle {
    if lock.checking() {
        return Rectangle::new()
            .width(FIELD_WIDTH)
            .height(26.0)
            .align_child(Center, Center)
            .child(
                Text::new("Verifying credentials…")
                    .size(11.5)
                    .font(fonts::BODY)
                    .weight(Weight::Medium)
                    .color(dark.accent),
            );
    }

    if show_error {
        let label = if attempts > 1 {
            format!("Wrong password ({attempts} attempts) — try again")
        } else {
            String::from("Wrong password — try again")
        };

        let badge = Rectangle::new()
            .width(FIELD_WIDTH)
            .height(26.0)
            .radius(Full)
            .fill(theme::with_opacity(dark.danger, 0.16))
            .border(1.0, theme::with_opacity(dark.danger, 0.50))
            .align_child(Center, Center)
            .child(
                Row::new(children![
                    Text::new(ALERT_ICON)
                        .size(13.0)
                        .font(fonts::NERD)
                        .tight()
                        .color(dark.danger),
                    Text::new(label)
                        .size(11.5)
                        .font(fonts::BODY)
                        .weight(Weight::Medium)
                        .color(dark.danger),
                ])
                .gap(7.0)
                .align(Center),
            );

        return badge;
    }

    Rectangle::new()
        .width(FIELD_WIDTH)
        .height(26.0)
        .align_child(Center, Center)
        .child(
            Text::new("Enter to unlock  ·  Esc to hide")
                .size(11.5)
                .font(fonts::BODY)
                .color(MUTED),
        )
}

// the field empties either way: a wrong password is typed again from scratch
fn submit(password: String) {
    if password.is_empty() {
        return;
    }

    Lock::unlock(&password);

    thread::spawn(curtain::open_when_accepted);

    {
        let mut state = Typing::write();
        state.text.clear();
        state.typing = false;
        state.reveal = false;
        state.show_error = false;
    }

    TextInput::set_text(INPUT, "");
}
