//! The touch keyboard. It only says what was pressed: `ui.rs` does the typing.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gtk::prelude::*;
use gtk::{gdk, glib, gsk};

#[derive(Clone, Copy)]
pub enum Press {
    Char(char),
    /// Another letter instead of the one just typed, chosen by holding its key.
    Swap(char, char),
    Backspace,
    Enter,
    Hide,
}

const LETTERS: usize = 0;
const SYMBOLS: usize = 1;
/// Every page without and with shift, in rows of 10, 9 and 9 keys.
const PAGES: [[[&str; 3]; 2]; 2] = [
    [
        ["qwertyuiop", "asdfghjkl", "zxcvbnm,."],
        ["QWERTYUIOP", "ASDFGHJKL", "ZXCVBNM!?"],
    ],
    [
        ["1234567890", "@#$%&-+()", "*\"':;!?/_"],
        ["~`|\\^=<>€£", "[]{},.§°¬", "«»¡¿¢¥±×÷"],
    ],
];
/// Letters that show others when held.
const HELD: [&str; 9] = [
    "aáàâãäåæ",
    "cç",
    "eéèêë",
    "iíìîï",
    "nñ",
    "oóòôõöøœ",
    "sß",
    "uúùûü",
    "yýÿ",
];
/// The width of one choice above a held key.
const CHOICE: i32 = 48;

// Drawn here, because the icon theme has no keys like these. On a grid of 24 by 24.
const SHIFT: &str = "M12 4 L20 12 H16 V18 H8 V12 H4 Z";
const CAPS: &str = "M12 4 L20 12 H16 V18 H8 V12 H4 Z M8 22 H16";
const BACKSPACE: &str = "M9 5 H21 V19 H9 L3 12 Z M12 9 L17 15 M17 9 L12 15";
const ENTER: &str = "M20 6 V13 H5 M9 9 L5 13 L9 17";
const HIDE: &str = "M3 4 H21 V14 H3 Z M7 10.5 H17 M7 7.5 H17 M9 18 L12 21 L15 18";

/// The letter itself and what holding it offers, or nothing.
fn held(letter: char) -> Vec<char> {
    let lower = letter.to_ascii_lowercase();
    let Some(all) = HELD.iter().find(|h| h.starts_with(lower)) else {
        return Vec::new();
    };
    let upper = |c: char| match c {
        // Would become SS.
        'ß' => 'ẞ',
        _ => c.to_uppercase().next().unwrap_or(c),
    };
    all.chars()
        .map(|c| if lower == letter { c } else { upper(c) })
        .collect()
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
enum Shift {
    #[default]
    Off,
    /// For one character.
    Once,
    Locked,
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct State {
    page: usize,
    shift: Shift,
}

impl State {
    fn char(self, row: usize, i: usize) -> char {
        let shifted = usize::from(self.shift != Shift::Off);
        let mut keys = PAGES[self.page][shifted][row].chars();
        keys.nth(i).unwrap_or(' ')
    }

    fn typed(mut self) -> Self {
        if self.shift == Shift::Once {
            self.shift = Shift::Off;
        }
        self
    }

    /// Pressing it twice quickly locks it. The symbols always lock, since shift is their second page.
    fn shift(mut self, twice: bool) -> Self {
        self.shift = match self.shift {
            Shift::Off if self.page == SYMBOLS => Shift::Locked,
            Shift::Off => Shift::Once,
            Shift::Once if twice => Shift::Locked,
            _ => Shift::Off,
        };
        self
    }

    /// Opens the symbols, or goes back to the letters.
    fn page(self) -> Self {
        Self {
            page: if self.page == SYMBOLS {
                LETTERS
            } else {
                SYMBOLS
            },
            shift: Shift::Off,
        }
    }
}

struct Keyboard {
    state: Cell<State>,
    /// The keys that change with the page, with their row and their place in it.
    chars: RefCell<Vec<(gtk::Label, usize, usize)>>,
    shifts: RefCell<Vec<gtk::Button>>,
    /// On the key that opens the symbols.
    page: gtk::Label,
    send: Box<dyn Fn(Press)>,
}

impl Keyboard {
    fn set(&self, state: State) {
        if self.state.replace(state) != state {
            self.refresh();
        }
    }

    fn refresh(&self) {
        let state = self.state.get();
        for (label, row, i) in &*self.chars.borrow() {
            label.set_text(state.char(*row, *i).encode_utf8(&mut [0; 4]));
        }
        self.page
            .set_text(if state.page == SYMBOLS { "abc" } else { "?123" });
        for button in &*self.shifts.borrow() {
            let caps = state.shift == Shift::Locked && state.page != SYMBOLS;
            button.set_child(Some(&icon(if caps { CAPS } else { SHIFT })));
            if state.shift == Shift::Off {
                button.remove_css_class("on");
            } else {
                button.add_css_class("on");
            }
        }
    }
}

/// Builds the keyboard, which calls `send` for every press. It's either the whole keyboard or the PIN pad,
/// and stays that way until the greeter ends. Never save which: it would tell that a password is a number.
pub fn new(send: impl Fn(Press) + 'static) -> gtk::Stack {
    let keyboard = Rc::new(Keyboard {
        state: Cell::default(),
        chars: RefCell::default(),
        shifts: RefCell::default(),
        page: gtk::Label::default(),
        send: Box::new(send),
    });
    // Two columns for each letter, so that a row can start half a key later.
    let grid = gtk::Grid::builder()
        .column_homogeneous(true)
        .row_homogeneous(true)
        .css_classes(["keyboard"])
        .build();

    for (row, start, count) in [(0, 0, 10), (1, 1, 9), (2, 2, 9)] {
        for i in 0..count {
            let label = gtk::Label::new(None);
            let typed = Rc::new(Cell::new(' '));
            let button = key(
                &label,
                false,
                glib::clone!(
                    #[strong]
                    keyboard,
                    #[strong]
                    typed,
                    move |_| {
                        let state = keyboard.state.get();
                        typed.set(state.char(row, i));
                        (keyboard.send)(Press::Char(typed.get()));
                        keyboard.set(state.typed());
                    }
                ),
            );
            hold(&keyboard, &button, typed, i < 5);
            grid.attach(&button, start + 2 * i as i32, row as i32, 2, 1);
            keyboard.chars.borrow_mut().push((label, row, i));
        }
    }

    for (button, column, row, width) in [
        (backspace(&keyboard), 20, 0, 2),
        (enter(&keyboard), 19, 1, 3),
        (
            action(&keyboard, &gtk::Label::new(None), "Space", Press::Char(' ')),
            6,
            3,
            13,
        ),
        (hide(&keyboard), 19, 3, 3),
    ] {
        grid.attach(&button, column, row, width, 1);
    }
    for column in [0, 20] {
        let button = key(
            &icon(SHIFT),
            false,
            glib::clone!(
                #[strong]
                keyboard,
                move |presses| {
                    let state = keyboard.state.get();
                    keyboard.set(state.shift(presses == 2));
                }
            ),
        );
        button.add_css_class("dark");
        button.update_property(&[gtk::accessible::Property::Label("Shift")]);
        grid.attach(&button, column, 2, 2, 1);
        keyboard.shifts.borrow_mut().push(button);
    }
    let symbols = key(
        &keyboard.page,
        false,
        glib::clone!(
            #[strong]
            keyboard,
            move |_| keyboard.set(keyboard.state.get().page())
        ),
    );
    symbols.add_css_class("dark");
    grid.attach(&symbols, 0, 3, 3, 1);
    keyboard.refresh();

    let stack = gtk::Stack::new();
    stack.add_child(&grid);
    let letters = key(
        &gtk::Label::new(Some("abc")),
        false,
        glib::clone!(
            #[weak]
            stack,
            #[weak]
            grid,
            move |_| stack.set_visible_child(&grid)
        ),
    );
    letters.add_css_class("dark");
    let pad = pin_pad(&keyboard, &letters);
    stack.add_child(&pad);
    let pin = key(
        &gtk::Label::new(Some("PIN")),
        false,
        glib::clone!(
            #[weak]
            stack,
            #[weak]
            pad,
            move |_| stack.set_visible_child(&pad)
        ),
    );
    pin.add_css_class("dark");
    pin.update_property(&[gtk::accessible::Property::Label("PIN, only numbers")]);
    grid.attach(&pin, 3, 3, 3, 1);
    stack
}

/// Only numbers, in the order of a phone. `letters` is the key that goes back.
fn pin_pad(keyboard: &Rc<Keyboard>, letters: &gtk::Button) -> adw::Clamp {
    let grid = gtk::Grid::builder()
        .column_homogeneous(true)
        .row_homogeneous(true)
        .css_classes(["keyboard", "pin"])
        .build();
    for (i, digit) in "1234567890".chars().enumerate() {
        let name = digit.to_string();
        let label = gtk::Label::new(Some(&name));
        let button = action(keyboard, &label, &name, Press::Char(digit));
        let i = if digit == '0' { 10 } else { i as i32 };
        grid.attach(&button, i % 3, i / 3, 1, 1);
    }
    grid.attach(&backspace(keyboard), 3, 0, 1, 1);
    grid.attach(&enter(keyboard), 3, 1, 1, 2);
    grid.attach(letters, 0, 3, 1, 1);
    grid.attach(&hide(keyboard), 2, 3, 2, 1);
    adw::Clamp::builder()
        .maximum_size(600)
        .tightening_threshold(600)
        .child(&grid)
        .build()
}

fn backspace(keyboard: &Rc<Keyboard>) -> gtk::Button {
    let button = action(keyboard, &icon(BACKSPACE), "Backspace", Press::Backspace);
    button.add_css_class("dark");
    button
}

fn enter(keyboard: &Rc<Keyboard>) -> gtk::Button {
    let button = action(keyboard, &icon(ENTER), "Enter", Press::Enter);
    button.add_css_class("enter");
    button
}

fn hide(keyboard: &Rc<Keyboard>) -> gtk::Button {
    let button = action(keyboard, &icon(HIDE), "Close the keyboard", Press::Hide);
    button.add_css_class("dark");
    button
}

/// A key that always does the same.
fn action(
    keyboard: &Rc<Keyboard>,
    face: &impl IsA<gtk::Widget>,
    name: &str,
    press: Press,
) -> gtk::Button {
    let button = key(
        face,
        matches!(press, Press::Backspace),
        glib::clone!(
            #[strong]
            keyboard,
            move |_| {
                if matches!(press, Press::Enter) {
                    keyboard.set(State::default());
                }
                (keyboard.send)(press);
            }
        ),
    );
    button.update_property(&[gtk::accessible::Property::Label(name)]);
    button
}

/// A key acts when the finger lands, not when it lifts, so fast typing with two thumbs keeps its order
/// and a finger that slides a bit still types. `press` gets the number of quick presses in a row.
fn key(face: &impl IsA<gtk::Widget>, repeat: bool, press: impl Fn(i32) + 'static) -> gtk::Button {
    // The button fills the whole cell and only its face is drawn, so there are no gaps between keys.
    let button = gtk::Button::builder()
        .child(face)
        .css_classes(["flat", "key"])
        .focusable(false)
        .hexpand(true)
        .vexpand(true)
        .build();
    let press = Rc::new(press);
    let held: Rc<RefCell<Option<glib::SourceId>>> = Rc::default();
    let finger = gtk::GestureClick::builder()
        .propagation_phase(gtk::PropagationPhase::Capture)
        .build();
    finger.connect_pressed(glib::clone!(
        #[weak]
        button,
        #[strong]
        held,
        move |_, presses, _, _| {
            button.add_css_class("down");
            press(presses);
            if repeat {
                let press = press.clone();
                let mut ticks = 0;
                let timer = glib::timeout_add_local(Duration::from_millis(60), move || {
                    ticks += 1;
                    if ticks > 7 {
                        press(1);
                    }
                    glib::ControlFlow::Continue
                });
                if let Some(old) = held.replace(Some(timer)) {
                    old.remove();
                }
            }
        }
    ));
    finger.connect_end(glib::clone!(
        #[weak]
        button,
        move |_, _| {
            button.remove_css_class("down");
            if let Some(timer) = held.take() {
                timer.remove();
            }
        }
    ));
    button.add_controller(finger);
    button
}

/// What's shown above a held key. Sliding sideways moves through it.
struct Choices {
    bubble: gtk::Popover,
    labels: Vec<gtk::Label>,
    chars: Vec<char>,
    /// The letter that's already typed, right above the finger.
    start: usize,
    now: usize,
}

impl Choices {
    fn open(key: &gtk::Button, letter: char, x: f64, rightwards: bool) -> Option<Self> {
        let mut chars = held(letter);
        if chars.is_empty() {
            return None;
        }
        // Near the right edge there's only room on the left.
        let (start, side) = if rightwards {
            (0, gtk::Align::Start)
        } else {
            chars.reverse();
            (chars.len() - 1, gtk::Align::End)
        };
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        let labels: Vec<_> = chars
            .iter()
            .map(|c| {
                let label = gtk::Label::new(Some(&c.to_string()));
                label.set_width_request(CHOICE);
                row.append(&label);
                label
            })
            .collect();
        labels[start].add_css_class("on");
        // It must not take the focus from the password.
        let bubble = gtk::Popover::builder()
            .child(&row)
            .autohide(false)
            .can_focus(false)
            .has_arrow(false)
            .position(gtk::PositionType::Top)
            .halign(side)
            .css_classes(["choices"])
            .build();
        let left = x as i32 - CHOICE / 2;
        bubble.set_pointing_to(Some(&gdk::Rectangle::new(left, 0, CHOICE, 1)));
        bubble.set_parent(key);
        bubble.popup();
        // The bubble is a surface of its own, and would take the finger from the key when it slides there.
        // GTK sets this area again at every layout.
        if let Some(surface) = bubble.surface() {
            let ignore = |surface: &gdk::Surface| {
                surface.set_input_region(Some(&gtk::cairo::Region::create()));
            };
            ignore(&surface);
            surface.connect_layout(move |surface, _, _| ignore(surface));
        }
        Some(Self {
            bubble,
            labels,
            chars,
            start,
            now: start,
        })
    }

    fn slide(&mut self, distance: f64) {
        let last = self.chars.len() as f64 - 1.0;
        let steps = (distance / f64::from(CHOICE)).round();
        self.labels[self.now].remove_css_class("on");
        self.now = (self.start as f64 + steps).clamp(0.0, last) as usize;
        self.labels[self.now].add_css_class("on");
    }
}

impl Drop for Choices {
    fn drop(&mut self) {
        self.bubble.unparent();
    }
}

/// Lets a key offer other letters when held. The letter itself was typed when the finger landed, so this
/// only replaces it if another one is chosen.
fn hold(keyboard: &Rc<Keyboard>, key: &gtk::Button, typed: Rc<Cell<char>>, rightwards: bool) {
    let timer: Rc<RefCell<Option<glib::SourceId>>> = Rc::default();
    let choices: Rc<RefCell<Option<Choices>>> = Rc::default();
    let stop = glib::clone!(
        #[strong]
        timer,
        #[strong]
        choices,
        move || {
            if let Some(timer) = timer.take() {
                timer.remove();
            }
            choices.take()
        }
    );
    let drag = gtk::GestureDrag::builder()
        .propagation_phase(gtk::PropagationPhase::Capture)
        .build();
    drag.connect_drag_begin(glib::clone!(
        #[weak]
        key,
        #[strong]
        typed,
        #[strong]
        choices,
        #[strong]
        stop,
        move |drag, x, _| {
            stop();
            let open = glib::clone!(
                #[strong]
                typed,
                #[strong]
                choices,
                #[strong]
                timer,
                #[weak]
                drag,
                move || {
                    timer.take();
                    let open = Choices::open(&key, typed.get(), x, rightwards);
                    if open.is_some() {
                        // Or the button could end this before the finger lifts.
                        drag.set_state(gtk::EventSequenceState::Claimed);
                    }
                    choices.replace(open);
                }
            );
            let wait = glib::timeout_add_local_once(Duration::from_millis(400), open);
            timer.replace(Some(wait));
        }
    ));
    drag.connect_drag_update(move |_, distance, _| {
        if let Some(choices) = &mut *choices.borrow_mut() {
            choices.slide(distance);
        }
    });
    drag.connect_cancel(glib::clone!(
        #[strong]
        stop,
        move |_, _| drop(stop())
    ));
    drag.connect_drag_end(glib::clone!(
        #[strong]
        keyboard,
        move |_, _, _| {
            if let Some(choices) = stop()
                && choices.now != choices.start
            {
                (keyboard.send)(Press::Swap(typed.get(), choices.chars[choices.now]));
            }
        }
    ));
    key.add_controller(drag);
}

/// Draws a path, on a grid of 24 by 24, in the color of the text.
fn icon(path: &'static str) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::builder()
        .content_width(24)
        .content_height(24)
        .build();
    area.set_draw_func(move |area, cr, width, height| {
        let Ok(path) = gsk::Path::parse(path) else {
            return;
        };
        let color = area.color();
        cr.set_source_rgba(
            color.red().into(),
            color.green().into(),
            color.blue().into(),
            color.alpha().into(),
        );
        cr.translate(f64::from(width - 24) / 2.0, f64::from(height - 24) / 2.0);
        cr.set_line_width(2.0);
        cr.set_line_join(gtk::cairo::LineJoin::Round);
        cr.set_line_cap(gtk::cairo::LineCap::Round);
        path.to_cairo(cr);
        // Cairo reports a failure on the context, and there's nothing to do about a missing icon.
        let _ = cr.stroke();
    });
    area
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_and_character() {
        let mut all = String::from(" ");
        for rows in PAGES.iter().flatten() {
            assert_eq!(rows.map(|r| r.chars().count()), [10, 9, 9], "{rows:?}");
            all.extend(rows.iter().copied());
        }
        for c in ' '..='~' {
            assert!(all.contains(c), "{c} is missing");
        }
        for path in [SHIFT, CAPS, BACKSPACE, ENTER, HIDE] {
            assert!(gsk::Path::parse(path).is_ok(), "{path}");
        }
    }

    #[test]
    fn shift_and_pages() {
        let start = State::default();
        let once = start.shift(false);
        assert_eq!((start.char(0, 0), once.char(0, 0)), ('q', 'Q'));
        assert_eq!(once.typed(), start);
        assert_eq!(once.shift(false), start);
        let locked = once.shift(true);
        assert_eq!(locked.typed(), locked);
        assert_eq!(locked.shift(false), start);

        let symbols = locked.page();
        assert_eq!(symbols.char(0, 0), '1');
        assert_eq!(symbols.shift(false).typed().char(0, 0), '~');
        assert_eq!(symbols.page(), start);
    }

    #[test]
    fn held_letters() {
        assert_eq!(held('e'), ['e', 'é', 'è', 'ê', 'ë']);
        assert_eq!(held('C'), ['C', 'Ç']);
        assert_eq!(held('S'), ['S', 'ẞ']);
        for nothing in ['q', '1', '~', ' '] {
            assert!(held(nothing).is_empty(), "{nothing}");
        }
    }
}
