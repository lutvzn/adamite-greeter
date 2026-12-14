//! The touch keyboard. It only says what was pressed: `ui.rs` does the typing.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gtk::prelude::*;
use gtk::{glib, gsk};

pub enum Press {
    Char(char),
    Backspace,
    Enter,
    Hide,
}

const LETTERS: usize = 0;
const SYMBOLS: usize = 1;
const ACCENTS: usize = 2;
/// Every page without and with shift, in rows of 10, 9 and 9 keys.
const PAGES: [[[&str; 3]; 2]; 3] = [
    [
        ["qwertyuiop", "asdfghjkl", "zxcvbnm,."],
        ["QWERTYUIOP", "ASDFGHJKL", "ZXCVBNM!?"],
    ],
    [
        ["1234567890", "@#$%&-+()", "*\"':;!?/_"],
        ["~`|\\^=<>€£", "[]{},.§°¬", "«»¡¿¢¥±×÷"],
    ],
    [
        ["áàâäãåæçéè", "êëíìîïñóò", "ôöõøúùûüß"],
        ["ÁÀÂÄÃÅÆÇÉÈ", "ÊËÍÌÎÏÑÓÒ", "ÔÖÕØÚÙÛÜẞ"],
    ],
];

// Drawn here, because the icon theme has no keys like these. On a grid of 24 by 24.
const SHIFT: &str = "M12 4 L20 12 H16 V18 H8 V12 H4 Z";
const CAPS: &str = "M12 4 L20 12 H16 V18 H8 V12 H4 Z M8 22 H16";
const BACKSPACE: &str = "M9 5 H21 V19 H9 L3 12 Z M12 9 L17 15 M17 9 L12 15";
const ENTER: &str = "M20 6 V13 H5 M9 9 L5 13 L9 17";
const HIDE: &str = "M3 4 H21 V14 H3 Z M7 10.5 H17 M7 7.5 H17 M9 18 L12 21 L15 18";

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

    /// Opens this page, or goes back to the letters.
    fn page(self, page: usize) -> Self {
        Self {
            page: if self.page == page { LETTERS } else { page },
            shift: Shift::Off,
        }
    }
}

struct Keyboard {
    state: Cell<State>,
    /// The keys that change with the page, with their row and their place in it.
    chars: RefCell<Vec<(gtk::Label, usize, usize)>>,
    shifts: RefCell<Vec<gtk::Button>>,
    /// The keys that open a page, with their usual text.
    pages: RefCell<Vec<(gtk::Label, usize, &'static str)>>,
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
        for (label, page, text) in &*self.pages.borrow() {
            label.set_text(if state.page == *page { "abc" } else { text });
        }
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

/// Builds the keyboard, which calls `send` for every press.
pub fn new(send: impl Fn(Press) + 'static) -> gtk::Grid {
    let keyboard = Rc::new(Keyboard {
        state: Cell::default(),
        chars: RefCell::default(),
        shifts: RefCell::default(),
        pages: RefCell::default(),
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
            let button = key(
                &label,
                false,
                glib::clone!(
                    #[strong]
                    keyboard,
                    move |_| {
                        let state = keyboard.state.get();
                        (keyboard.send)(Press::Char(state.char(row, i)));
                        keyboard.set(state.typed());
                    }
                ),
            );
            grid.attach(&button, start + 2 * i as i32, row as i32, 2, 1);
            keyboard.chars.borrow_mut().push((label, row, i));
        }
    }

    let backspace = key(
        &icon(BACKSPACE),
        true,
        glib::clone!(
            #[strong]
            keyboard,
            move |_| (keyboard.send)(Press::Backspace)
        ),
    );
    let enter = key(
        &icon(ENTER),
        false,
        glib::clone!(
            #[strong]
            keyboard,
            move |_| {
                keyboard.set(State::default());
                (keyboard.send)(Press::Enter);
            }
        ),
    );
    let space = key(
        &gtk::Label::new(None),
        false,
        glib::clone!(
            #[strong]
            keyboard,
            move |_| (keyboard.send)(Press::Char(' '))
        ),
    );
    let hide = key(
        &icon(HIDE),
        false,
        glib::clone!(
            #[strong]
            keyboard,
            move |_| (keyboard.send)(Press::Hide)
        ),
    );
    for (button, name, class, column, row, width) in [
        (&backspace, "Backspace", "dark", 20, 0, 2),
        (&enter, "Enter", "enter", 19, 1, 3),
        (&space, "Space", "space", 5, 3, 14),
        (&hide, "Close the keyboard", "dark", 19, 3, 3),
    ] {
        button.add_css_class(class);
        button.update_property(&[gtk::accessible::Property::Label(name)]);
        grid.attach(button, column, row, width, 1);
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
    for (page, text, column, width) in [(SYMBOLS, "?123", 0, 3), (ACCENTS, "áé", 3, 2)] {
        let label = gtk::Label::new(None);
        let button = key(
            &label,
            false,
            glib::clone!(
                #[strong]
                keyboard,
                move |_| keyboard.set(keyboard.state.get().page(page))
            ),
        );
        button.add_css_class("dark");
        grid.attach(&button, column, 3, width, 1);
        keyboard.pages.borrow_mut().push((label, page, text));
    }
    keyboard.refresh();
    grid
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

        let symbols = locked.page(SYMBOLS);
        assert_eq!(symbols.char(0, 0), '1');
        assert_eq!(symbols.shift(false).typed().char(0, 0), '~');
        assert_eq!(symbols.page(ACCENTS).char(0, 0), 'á');
        assert_eq!(symbols.page(SYMBOLS), start);
    }
}
