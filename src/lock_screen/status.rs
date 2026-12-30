use amane::{
    Battery, Center, Color, Column, End, Full, Link, Media, Network, Padding, Pointer, Rectangle,
    Row, Service, Shadow, Stack, Start, Text, Weight, Widget, children,
};

use super::password::{self, PowerAction, Typing};
use crate::fonts;
use crate::theme::{self, Theme};

const MARGIN_X: f32 = 28.0;
const MARGIN_BOTTOM: f32 = 26.0;
const DOCK_HEIGHT: f32 = 44.0;

const MEDIA_WIDTH: f32 = 316.0;
const HINT_WIDTH: f32 = 278.0;
const HINT_HEIGHT: f32 = 36.0;

const GLASS_FILL: Color = Color::rgba(0x10, 0x13, 0x18, 0xb8);
const GLASS_BORDER: Color = Color::rgba(0xff, 0xff, 0xff, 0x22);
const GLASS_SHADOW: Color = Color::rgba(0x00, 0x00, 0x00, 0x60);

const WHITE: Color = Color::rgb(0xf5, 0xf7, 0xfa);
const MUTED: Color = Color::rgba(0xff, 0xff, 0xff, 0xb0);
const SUBTLE_FILL: Color = Color::rgba(0xff, 0xff, 0xff, 0x14);
const DIVIDER: Color = Color::rgba(0xff, 0xff, 0xff, 0x26);

const LOCK_ICON: &str = "\u{f033e}";
const MUSIC_ICON: &str = "\u{f0388}";
const PREV_ICON: &str = "\u{f04ae}";
const PLAY_ICON: &str = "\u{f040a}";
const PAUSE_ICON: &str = "\u{f03e4}";
const NEXT_ICON: &str = "\u{f04ad}";

const WIFI_ICON: &str = "\u{f05a9}";
const WIRED_ICON: &str = "\u{f0200}";
const OFFLINE_ICON: &str = "\u{f05aa}";

const SLEEP_ICON: &str = "\u{f04b2}";
const REBOOT_ICON: &str = "\u{f0709}";
const POWER_ICON: &str = "\u{23fb}";

// bottom-left media controls (if playing), bottom-center unlock hint, bottom-right status & power
pub fn view(width: f32, height: f32, shown: f32, dark: &Theme) -> Stack {
    let y = height - DOCK_HEIGHT - MARGIN_BOTTOM;

    let mut layers: Vec<Box<dyn Widget>> = Vec::new();

    if let Some(media_pill) = media(dark) {
        layers.push(Box::new(media_pill.translate(MARGIN_X, y)));
    }

    if shown < 0.99 {
        let hint_x = (width - HINT_WIDTH) / 2.0;
        let hint_y = height - HINT_HEIGHT - MARGIN_BOTTOM - 4.0;

        layers.push(Box::new(
            hint(dark).translate(hint_x, hint_y).opacity(1.0 - shown),
        ));
    }

    let confirm = Typing::read().power_confirm;

    let (status_pill, status_width) = right_pill(dark, confirm);
    let right_x = width - status_width - MARGIN_X;

    if let Some(action) = confirm {
        let banner_width = status_width.max(264.0);
        let banner_x = width - banner_width - MARGIN_X;
        let banner_y = y - 40.0;

        layers.push(Box::new(
            confirm_banner(action, banner_width, dark).translate(banner_x, banner_y),
        ));
    }

    layers.push(Box::new(status_pill.translate(right_x, y)));

    Stack::new(layers).width(width).height(height)
}

// subtle clickable hint capsule at bottom center
fn hint(dark: &Theme) -> Rectangle {
    let icon = Text::new(LOCK_ICON)
        .size(13.0)
        .font(fonts::NERD)
        .tight()
        .color(dark.accent);

    let label = Text::new("Type password or click to unlock")
        .size(12.5)
        .font(fonts::BODY)
        .color(Color::rgba(0xff, 0xff, 0xff, 0xd8));

    Rectangle::new()
        .width(HINT_WIDTH)
        .height(HINT_HEIGHT)
        .radius(Full)
        .fill(GLASS_FILL)
        .border(1.0, GLASS_BORDER)
        .shadow(Shadow::drop(GLASS_SHADOW).blur(14.0).offset(0.0, 4.0))
        .cursor(Pointer)
        .on_click(|_| password::open())
        .align_child(Center, Center)
        .child(Row::new(children![icon, label]).gap(9.0).align(Center))
}

// compact now-playing pill on the bottom left; omitted completely when nothing is playing
fn media(dark: &Theme) -> Option<Rectangle> {
    let media = Media::read();

    let title = media.title();
    if title.is_empty() {
        return None;
    }

    let artist = media.artist();
    let playing = media.playing();

    let badge = Rectangle::new()
        .width(28.0)
        .height(28.0)
        .radius(9.0)
        .fill(theme::with_opacity(dark.accent, 0.22))
        .align_child(Center, Center)
        .child(
            Text::new(MUSIC_ICON)
                .size(14.0)
                .font(fonts::NERD)
                .tight()
                .color(dark.accent),
        );

    let title_box = Rectangle::new()
        .width(154.0)
        .height(16.0)
        .align_child(Start, Center)
        .child(
            Text::new(title)
                .size(12.0)
                .font(fonts::BODY)
                .weight(Weight::Medium)
                .color(WHITE)
                .elide(),
        );

    let subtitle = if artist.is_empty() { "Media" } else { artist };

    let artist_box = Rectangle::new()
        .width(154.0)
        .height(14.0)
        .align_child(Start, Center)
        .child(
            Text::new(subtitle)
                .size(10.5)
                .font(fonts::BODY)
                .color(MUTED)
                .elide(),
        );

    let info = Column::new(children![title_box, artist_box]).gap(1.0);

    let play_icon = if playing { PAUSE_ICON } else { PLAY_ICON };

    let controls = Row::new(children![
        media_button(PREV_ICON, false, dark, |_| Media::previous()),
        media_button(play_icon, true, dark, |_| Media::play_pause()),
        media_button(NEXT_ICON, false, dark, |_| Media::next()),
    ])
    .gap(4.0)
    .align(Center);

    let row = Row::new(children![badge, info, controls])
        .gap(10.0)
        .align(Center);

    Some(
        Rectangle::new()
            .width(MEDIA_WIDTH)
            .height(DOCK_HEIGHT)
            .radius(Full)
            .fill(GLASS_FILL)
            .border(1.0, GLASS_BORDER)
            .shadow(Shadow::drop(GLASS_SHADOW).blur(16.0).offset(0.0, 5.0))
            .padding(Padding {
                top: 0.0,
                right: 10.0,
                bottom: 0.0,
                left: 10.0,
            })
            .align_child(Start, Center)
            .child(row),
    )
}

fn media_button(
    icon: &str,
    primary: bool,
    dark: &Theme,
    on_click: impl Fn(amane::Button) + 'static,
) -> Rectangle {
    let (bg, fg) = if primary {
        (dark.accent, dark.on_accent)
    } else {
        (SUBTLE_FILL, WHITE)
    };

    Rectangle::new()
        .width(28.0)
        .height(28.0)
        .radius(14.0)
        .fill(bg)
        .cursor(Pointer)
        .on_click(on_click)
        .align_child(Center, Center)
        .child(
            Text::new(icon)
                .size(13.0)
                .font(fonts::NERD)
                .tight()
                .color(fg),
        )
}

// network + battery + sleep / reboot / shutdown (all 3 use 2-click confirm)
fn right_pill(dark: &Theme, confirm: Option<PowerAction>) -> (Rectangle, f32) {
    let network = Network::read();
    let battery = Battery::read();

    let (net_icon, net_color) = match network.link() {
        Link::Wifi => (WIFI_ICON, WHITE),
        Link::Wired | Link::Other => (WIRED_ICON, WHITE),
        Link::Offline => (OFFLINE_ICON, MUTED),
    };

    let net = Rectangle::new()
        .width(20.0)
        .height(20.0)
        .align_child(Center, Center)
        .child(
            Text::new(net_icon)
                .size(15.0)
                .font(fonts::NERD)
                .tight()
                .color(net_color),
        );

    let mut items: Vec<Box<dyn Widget>> = vec![Box::new(net)];
    let mut width = 26.0 + 20.0; // padding (14 + 12) + network icon

    if battery.present() {
        let percent = battery.percent();
        let charging = battery.charging();

        let bat_icon = battery_icon(percent, charging);
        let bat_color = if charging {
            dark.success
        } else if percent <= 20 {
            dark.danger
        } else {
            WHITE
        };

        let bat = Row::new(children![
            Text::new(bat_icon)
                .size(15.0)
                .font(fonts::NERD)
                .tight()
                .color(bat_color),
            Text::new(format!("{percent}%"))
                .size(12.5)
                .font(fonts::BODY)
                .weight(Weight::Medium)
                .color(WHITE),
        ])
        .gap(5.0)
        .align(Center);

        items.push(Box::new(bat));
        width += 10.0 + 58.0;
    }

    let sep = Rectangle::new().width(1.0).height(18.0).fill(DIVIDER);
    items.push(Box::new(sep));

    let power = Row::new(children![
        power_button(
            SLEEP_ICON,
            confirm == Some(PowerAction::Sleep),
            dark,
            |_| password::trigger_power(PowerAction::Sleep),
        ),
        power_button(
            REBOOT_ICON,
            confirm == Some(PowerAction::Reboot),
            dark,
            |_| password::trigger_power(PowerAction::Reboot),
        ),
        power_button(
            POWER_ICON,
            confirm == Some(PowerAction::Poweroff),
            dark,
            |_| password::trigger_power(PowerAction::Poweroff),
        ),
    ])
    .gap(4.0)
    .align(Center);

    items.push(Box::new(power));
    width += 10.0 + 1.0 + 10.0 + 98.0;

    let pill = Rectangle::new()
        .width(width)
        .height(DOCK_HEIGHT)
        .radius(Full)
        .fill(GLASS_FILL)
        .border(1.0, GLASS_BORDER)
        .shadow(Shadow::drop(GLASS_SHADOW).blur(16.0).offset(0.0, 5.0))
        .padding(Padding {
            top: 0.0,
            right: 10.0,
            bottom: 0.0,
            left: 14.0,
        })
        .align_child(End, Center)
        .child(Row::new(items).gap(10.0).align(Center));

    (pill, width)
}

fn power_button(
    icon: &str,
    armed: bool,
    dark: &Theme,
    on_click: impl Fn(amane::Button) + 'static,
) -> Rectangle {
    let (bg, fg) = if armed {
        (dark.accent, dark.on_accent)
    } else {
        (SUBTLE_FILL, WHITE)
    };

    Rectangle::new()
        .width(30.0)
        .height(30.0)
        .radius(15.0)
        .fill(bg)
        .cursor(Pointer)
        .on_click(on_click)
        .align_child(Center, Center)
        .child(
            Text::new(icon)
                .size(14.5)
                .font(fonts::NERD)
                .tight()
                .color(fg),
        )
}

fn confirm_banner(action: PowerAction, width: f32, dark: &Theme) -> Rectangle {
    let (icon, label) = match action {
        PowerAction::Sleep => (SLEEP_ICON, "Click again to suspend"),
        PowerAction::Reboot => (REBOOT_ICON, "Click again to reboot"),
        PowerAction::Poweroff => (POWER_ICON, "Click again to power off"),
    };

    let content = Row::new(children![
        Text::new(icon)
            .size(13.0)
            .font(fonts::NERD)
            .tight()
            .color(dark.accent),
        Text::new(label)
            .size(11.5)
            .font(fonts::BODY)
            .weight(Weight::Medium)
            .color(dark.accent),
        Text::new("·  Esc")
            .size(11.0)
            .font(fonts::BODY)
            .color(MUTED),
    ])
    .gap(7.0)
    .align(Center);

    Rectangle::new()
        .width(width)
        .height(32.0)
        .radius(Full)
        .fill(Color::rgba(0x10, 0x13, 0x18, 0xdc))
        .border(1.0, theme::with_opacity(dark.accent, 0.72))
        .shadow(Shadow::drop(GLASS_SHADOW).blur(14.0).offset(0.0, 4.0))
        .align_child(Center, Center)
        .child(content)
}

fn battery_icon(percent: u8, charging: bool) -> &'static str {
    if charging {
        return "\u{f06a5}";
    }

    match percent {
        91.. => "\u{f0079}",
        81..=90 => "\u{f0082}",
        71..=80 => "\u{f0081}",
        61..=70 => "\u{f0080}",
        51..=60 => "\u{f007f}",
        41..=50 => "\u{f007e}",
        31..=40 => "\u{f007d}",
        21..=30 => "\u{f007c}",
        11..=20 => "\u{f007b}",
        _ => "\u{f007a}",
    }
}
