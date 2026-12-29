mod card;
mod state;

use amane::{
    Center, Color, Column, Full, Key, Keyboard, Layer, LayerWindow, Monitor, Padding, Parent,
    Pointer, Rectangle, Row, Scroll, Service, SpaceBetween, Stack, Text, Vertical, Weight,
    Widget, Zone, children,
};

use card::Place;

use super::Wallpaper;
use crate::fonts;
use crate::settings::Settings;
use crate::theme;

pub use state::{Picker, list_folder};

// the band's height, leaving at least this much of the screen above and below
const HEIGHT: f32 = 460.0;
const SCREEN_GAP: f32 = 72.0;

// the search pill and bottom filename row
const SEARCH_WIDTH: f32 = 440.0;
const SEARCH_HEIGHT: f32 = 40.0;
const BAR_ROW_HEIGHT: f32 = 48.0;
const CAROUSEL_GAP: f32 = 56.0;

// the cards' largest size, and how much of the band's width one may take
const CARD_WIDTH: f32 = 360.0;
const CARD_HEIGHT: f32 = 240.0;
const CARD_SHARE: f32 = 0.34;

const MARGIN: f32 = 24.0;

// how many cards fit along the carousel, and how far past each side it runs
const VISIBLE_CARDS: f32 = 7.0;
const OVERHANG: f32 = 0.12;

const TINT: f32 = 0.48;

const SEARCH_ICON: &str = "\u{f0349}";
const CLEAR_ICON: &str = "\u{f0156}";

/*
 * the wallpaper behind the band, blurred and tinted, with a live search bar,
 * carousel cards, and filename caption; above everything, and only open while shown
 */
pub fn view(monitor: &Monitor) -> LayerWindow {
    let theme = theme::current();

    let picker = Picker::read();

    let screen_width = monitor.width as f32;
    let screen_height = monitor.height as f32;

    let height = f32::min(HEIGHT, screen_height - SCREEN_GAP);
    let carousel_height = (height - BAR_ROW_HEIGHT * 2.0).max(160.0);

    let opacity = picker.opacity.value();

    let visible = picker.shown || opacity > 0.0;

    let keyboard = if picker.shown {
        Keyboard::Exclusive
    } else {
        Keyboard::None
    };

    // as tall as the screen and moved up, so it lines up with the wallpaper around the band
    let top = (screen_height - height) / 2.0;

    let opaque = Settings::read().flag("reduce_transparency");

    let backdrop = Rectangle::new()
        .width(screen_width)
        .height(screen_height)
        .fill(super::blurred(screen_width, screen_height))
        .translate(0.0, -top);

    // an alpha in the color, since fading the rectangle would give it a canvas of its own
    let tint = if opaque { 1.0 } else { TINT };

    let tint_alpha = (tint * 255.0).round() as u8;

    let surface = theme.surface;

    let tint = Rectangle::new()
        .width(Parent)
        .height(Parent)
        .fill(Color::rgba(
            surface.red(),
            surface.green(),
            surface.blue(),
            tint_alpha,
        ));

    let middle: Box<dyn Widget> = if picker.all_files.is_empty() {
        Box::new(empty(&theme, carousel_height))
    } else if picker.files.is_empty() {
        Box::new(no_matches(&picker.query, &theme, carousel_height))
    } else {
        Box::new(carousel(&picker, screen_width, carousel_height))
    };

    let content = Column::new(vec![
        Box::new(search_bar(&picker, &theme, screen_width)),
        middle,
        Box::new(caption(&picker, &theme, screen_width)),
    ])
    .width(Parent)
    .height(Parent);

    let band = Stack::new(vec![Box::new(backdrop), Box::new(tint), Box::new(content)])
        .width(Parent)
        .height(Parent);

    let band = Rectangle::new()
        .width(Parent)
        .height(Parent)
        .on_scroll(scroll_carousel)
        .child(band);

    LayerWindow::new()
        .width(Full)
        .height(height)
        .align_vertical(Vertical::Middle)
        .layer(Layer::Overlay)
        .space(Zone::Ignore)
        .keyboard(keyboard)
        .namespace("wallpaper-picker")
        .visible(visible)
        .on_key(key_pressed)
        .child(
            Rectangle::new()
                .width(Parent)
                .height(Parent)
                .opacity(opacity)
                .child(band),
        )
}

fn search_bar(picker: &Picker, theme: &theme::Theme, screen_width: f32) -> Rectangle {
    let width = SEARCH_WIDTH.min(screen_width - 48.0);
    let searching = !picker.query.is_empty();

    let icon = Text::new(SEARCH_ICON)
        .size(16.0)
        .font(fonts::NERD)
        .color(if searching {
            theme.accent
        } else {
            theme.muted_text
        });

    let mut left_items: Vec<Box<dyn Widget>> = vec![Box::new(icon)];

    if searching {
        left_items.push(Box::new(
            Text::new(picker.query.clone())
                .size(14.0)
                .font(fonts::BODY)
                .color(theme.text),
        ));
        left_items.push(Box::new(
            Rectangle::new().width(1.5).height(16.0).fill(theme.accent),
        ));
    } else {
        left_items.push(Box::new(
            Text::new("Type to search wallpapers...")
                .size(14.0)
                .font(fonts::BODY)
                .color(theme.muted_text),
        ));
    }

    let left = Row::new(left_items).gap(8.0).align(Center);

    let count_text = if searching {
        format!("{} / {}", picker.files.len(), picker.all_files.len())
    } else {
        format!("{}", picker.all_files.len())
    };

    let mut right_items: Vec<Box<dyn Widget>> = vec![Box::new(
        Text::new(count_text)
            .size(12.0)
            .font(fonts::BODY)
            .color(theme.muted_text),
    )];

    if searching {
        let clear = Rectangle::new()
            .width(24.0)
            .height(24.0)
            .radius(Full)
            .cursor(Pointer)
            .on_click(|_| Picker::write().clear_query())
            .align_child(Center, Center)
            .child(
                Text::new(CLEAR_ICON)
                    .size(14.0)
                    .font(fonts::NERD)
                    .color(theme.secondary_text),
            );

        right_items.push(Box::new(clear));
    }

    let right = Row::new(right_items).gap(6.0).align(Center);

    let pill = Rectangle::new()
        .width(width)
        .height(SEARCH_HEIGHT)
        .radius(Full)
        .fill(theme.surface)
        .padding(Padding {
            top: 0.0,
            right: 12.0,
            bottom: 0.0,
            left: 16.0,
        })
        .child(
            Row::new(children![left, right])
                .width(Parent)
                .height(Parent)
                .justify(SpaceBetween)
                .align(Center),
        );

    Rectangle::new()
        .width(screen_width)
        .height(BAR_ROW_HEIGHT)
        .align_child(Center, Center)
        .child(pill)
}

fn caption(picker: &Picker, theme: &theme::Theme, screen_width: f32) -> Rectangle {
    let row = Rectangle::new()
        .width(screen_width)
        .height(BAR_ROW_HEIGHT)
        .align_child(Center, Center);

    let Some(selected) = picker.selected() else {
        return row;
    };

    row.child(
        Text::new(state::display_name(selected))
            .size(13.0)
            .font(fonts::BODY)
            .weight(Weight::Medium)
            .color(theme.text),
    )
}

/*
 * like a carousel on a straight line: the line runs a little past both
 * sides, cards are spread evenly along it, and each gets smaller and
 * darker the further it is from the middle; the list wraps around
 */
fn carousel(picker: &Picker, width: f32, height: f32) -> Stack {
    let count = picker.files.len() as f32;

    let inside = width - MARGIN * 2.0;

    let line = inside * (1.0 + OVERHANG * 2.0);
    let spacing = line / VISIBLE_CARDS;

    let card_width = f32::min(CARD_WIDTH, width * CARD_SHARE);
    let card_height = f32::min(CARD_HEIGHT, height - CAROUSEL_GAP);

    let position = picker.position.value();

    let mut places = Vec::new();

    for (index, path) in picker.files.iter().enumerate() {
        // how far from the middle, the short way round
        let distance = (index as f32 - position + count / 2.0).rem_euclid(count) - count / 2.0;

        let prominence = 1.0 - distance.abs() * spacing / (line / 2.0);

        if prominence < 0.0 {
            continue;
        }

        let place = Place {
            x: width / 2.0 + distance * spacing,
            y: height / 2.0,
            width: card_width,
            height: card_height,
            prominence,
            offset: distance.round() as i64,
        };

        places.push((path, place));
    }

    // the middle card is drawn last, so it lies on top
    places.sort_by(|first, second| first.1.prominence.total_cmp(&second.1.prominence));

    let mut cards: Vec<Box<dyn Widget>> = Vec::new();

    for (path, place) in places {
        cards.push(Box::new(card::view(path, place)));
    }

    Stack::new(cards).width(Parent).height(height)
}

fn empty(theme: &theme::Theme, height: f32) -> Rectangle {
    let title = Text::new("No wallpapers found")
        .size(16.0)
        .font(fonts::BODY)
        .color(theme.text);

    let folder = Text::new(state::folder())
        .size(11.0)
        .font(fonts::BODY)
        .color(theme.muted_text);

    Rectangle::new()
        .width(Parent)
        .height(height)
        .align_child(Center, Center)
        .child(Column::new(children![title, folder]).gap(8.0).align(Center))
}

fn no_matches(query: &str, theme: &theme::Theme, height: f32) -> Rectangle {
    let title = Text::new(format!("No matching wallpapers for \"{query}\""))
        .size(15.0)
        .font(fonts::BODY)
        .color(theme.text);

    let hint = Text::new("Press Backspace or Esc to clear")
        .size(12.0)
        .font(fonts::BODY)
        .color(theme.muted_text);

    Rectangle::new()
        .width(Parent)
        .height(height)
        .align_child(Center, Center)
        .child(Column::new(children![title, hint]).gap(8.0).align(Center))
}

fn scroll_carousel(scroll: Scroll) {
    let mut picker = Picker::write();

    if !picker.shown {
        return;
    }

    let delta = if scroll.y.abs() >= scroll.x.abs() {
        scroll.y
    } else {
        scroll.x
    };

    if delta > 0.0 {
        picker.slide(1);
    } else if delta < 0.0 {
        picker.slide(-1);
    }
}

pub fn ipc(arguments: &[String]) -> String {
    let command = arguments.first().map(String::as_str).unwrap_or("toggle");

    let current = Wallpaper::read().path.clone();

    let mut picker = Picker::write();

    match command {
        "show" => picker.show(&current),
        "hide" => picker.hide(),
        _ if picker.shown => picker.hide(),
        _ => picker.show(&current),
    }

    String::from("ok")
}

fn key_pressed(key: Key) {
    let mut picker = Picker::write();

    if !picker.shown {
        return;
    }

    match key {
        Key::Left | Key::Up => picker.slide(-1),
        Key::Right | Key::Down => picker.slide(1),
        Key::Character(ch) => picker.push_char(ch),
        Key::Space => picker.push_char(' '),
        Key::Backspace => picker.pop_char(),
        Key::Escape if !picker.query.is_empty() => picker.clear_query(),
        Key::Escape => picker.hide(),

        Key::Enter => {
            if let Some(path) = picker.selected().cloned() {
                super::choose(&path);
            }

            picker.hide();
        }

        _ => {}
    }
}
