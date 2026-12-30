mod curtain;
mod logind;
mod password;
mod status;

use std::thread;

use amane::{
    Center, Color, Column, Full, Gradient, Image, Key, LayerWindow, Lock, Monitor, Padding, Parent,
    Rectangle, Row, Service, Shadow, Stack, Text, Weight, children,
};

use crate::clock::Clock;
use crate::floating::Weather;
use crate::fonts;
use crate::motion::{self, DEFAULT_SPATIAL};
use crate::profile::Profile;
use crate::settings::Settings;
use crate::theme::{self, Theme};
use crate::wallpaper::{self, Wallpaper};

pub use curtain::Curtain;
pub use logind::Logind;

use password::Typing;

const WHITE: Color = Color::rgb(0xf7, 0xf8, 0xfa);
const MUTED: Color = Color::rgba(0xff, 0xff, 0xff, 0xc8);

// the wallpaper is darkened this much by the curtain, kept public for wallpaper.rs
pub const DIM: u8 = 122;

// on every monitor while the session is locked
pub fn view(monitor: &Monitor) -> LayerWindow {
    let width = monitor.width as f32;
    let height = monitor.height as f32;

    // lock screen backdrop is always dark, so derive vivid dark-mode accents from wallpaper
    let dark = theme::for_mode(Some(false));
    let lock = Lock::read();
    let typing = Typing::read();

    let awake = typing.typing || typing.opened || lock.checking() || typing.show_error;
    drop(typing);

    let shown = motion::follow("lock:awake", if awake { 1.0 } else { 0.0 }, DEFAULT_SPATIAL);

    let sharp = Rectangle::new()
        .width(Parent)
        .height(Parent)
        .fill(Image::cover(&Wallpaper::read().shown));

    // pre-blurred downscaled wallpaper decoded once (zero per-frame blur cost)
    let blurred = Rectangle::new()
        .width(Parent)
        .height(Parent)
        .fill(wallpaper::blurred(width, height))
        .opacity(shown * 0.92);

    // cinematic vertical vignette: crisp contrast at top/bottom while keeping center vivid
    let vignette = Rectangle::new()
        .width(Parent)
        .height(Parent)
        .fill(Gradient::linear(
            180.0,
            [
                (0.0, Color::rgba(0, 0, 0, 152)),
                (0.45, Color::rgba(0, 0, 0, 84)),
                (1.0, Color::rgba(0, 0, 0, 170)),
            ],
        ));

    // gentle extra dim when the unlock card rises, ensuring legibility on bright wallpapers
    let awake_dim = Rectangle::new()
        .width(Parent)
        .height(Parent)
        .fill(Color::rgba(0, 0, 0, 62))
        .opacity(shown);

    let card_y = (height * 0.48).max(260.0) + 18.0 * (1.0 - shown);

    let card = Rectangle::new()
        .width(width)
        .height(password::HEIGHT)
        .translate(password::shake_offset(), card_y)
        .opacity(shown)
        .align_child(Center, Center)
        .child(password::view(&lock, &dark));

    // the compositor sizes lock screens to the monitor, so the window's own size is never used
    LayerWindow::new()
        .width(1.0)
        .height(1.0)
        .on_key(|key| {
            if key == Key::Escape {
                password::dismiss();
            }
        })
        .child(Stack::new(children![
            sharp,
            blurred,
            vignette,
            awake_dim,
            hero(width, height, shown, &dark),
            card,
            status::view(width, height, shown, &dark),
        ]))
}

// greeting, large clock, and date + weather glass chip
fn hero(width: f32, height: f32, shown: f32, dark: &Theme) -> Rectangle {
    let clock = Clock::read();
    let profile = Profile::read();

    let time_size = (width * 0.078).clamp(82.0, 118.0);

    let greeting = format!("{}, {}", greeting_for(clock.hour()), profile.name());

    let greeting = Text::new(greeting)
        .size(15.0)
        .font(fonts::BODY)
        .weight(Weight::Medium)
        .color(Color::rgba(0xff, 0xff, 0xff, 0xd4));

    let time = Text::new(clock.time(false))
        .size(time_size)
        .font(fonts::BODY)
        .weight(Weight::Bold)
        .color(WHITE);

    let chip = date_weather_chip(&clock.date(), dark);

    let column = Column::new(children![greeting, time, chip])
        .gap(6.0)
        .align(Center);

    let top = (height * 0.14).max(54.0) - 24.0 * shown;

    Rectangle::new()
        .width(width)
        .height(time_size * 1.4 + 78.0)
        .translate(0.0, top)
        .align_child(Center, Center)
        .child(column)
}

// frosted pill showing date, plus live weather when available
fn date_weather_chip(date: &str, dark: &Theme) -> Rectangle {
    let weather = Weather::read();
    let unit = if Settings::read().text("weather_unit") == "fahrenheit" {
        "°F"
    } else {
        "°C"
    };

    let date_label = Text::new(date)
        .size(14.0)
        .font(fonts::BODY)
        .weight(Weight::Medium)
        .color(WHITE);

    let mut parts: Vec<Box<dyn amane::Widget>> = vec![Box::new(date_label)];
    let mut chip_width = 36.0 + (date.chars().count() as f32) * 8.2;

    if let Some(temp) = weather.temperature {
        let dot = Text::new("•")
            .size(13.0)
            .font(fonts::BODY)
            .color(theme::with_opacity(dark.accent, 0.9));

        let icon = Text::new(weather.icon())
            .size(15.0)
            .font(fonts::NERD)
            .tight()
            .color(dark.accent);

        let reading = format!("{:.0}{unit}  {}", temp.round(), weather.condition());
        let reading_len = reading.chars().count() as f32;

        let label = Text::new(reading).size(13.5).font(fonts::BODY).color(MUTED);

        parts.push(Box::new(dot));
        parts.push(Box::new(icon));
        parts.push(Box::new(label));

        chip_width += 56.0 + reading_len * 7.6;
    }

    Rectangle::new()
        .width(chip_width.clamp(210.0, 560.0))
        .height(34.0)
        .radius(Full)
        .fill(Color::rgba(0x10, 0x13, 0x18, 0xa8))
        .border(1.0, Color::rgba(0xff, 0xff, 0xff, 0x20))
        .shadow(
            Shadow::drop(Color::rgba(0, 0, 0, 0x55))
                .blur(14.0)
                .offset(0.0, 4.0),
        )
        .padding(Padding {
            top: 0.0,
            right: 16.0,
            bottom: 0.0,
            left: 16.0,
        })
        .align_child(Center, Center)
        .child(Row::new(parts).gap(9.0).align(Center))
}

fn greeting_for(hour: i64) -> &'static str {
    match hour {
        5..=11 => "Good morning",
        12..=16 => "Good afternoon",
        17..=20 => "Good evening",
        _ => "Good night",
    }
}

// locks the session, the same as `loginctl lock-session`
pub fn ipc(_arguments: &[String]) -> String {
    thread::spawn(logind::start);

    String::from("ok")
}
