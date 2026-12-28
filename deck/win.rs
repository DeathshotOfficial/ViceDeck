// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! The live mouse and keyboard, turned into the deck's own terms.

use std::time::{Duration, Instant};

use super::{Deck, Key, Pointer, pad};
use crate::model::{Backend, Input, Menu};
use crate::{knobs, poll};

const BACKSPACE: u8 = 0x08;

/// The keys the number field reads, and what each types.
const KEYS: [(u8, Key); 32] = {
    let mut k = [(0u8, Key::Enter); 32];
    let mut i = 0;
    while i < 10 {
        k[i] = (0x30 + i as u8, Key::Char((b'0' + i as u8) as char));
        k[10 + i] = (0x60 + i as u8, Key::Char((b'0' + i as u8) as char));
        i += 1;
    }
    k[20] = (0xBE, Key::Char('.'));
    k[21] = (0x6E, Key::Char('.'));
    k[22] = (0xBD, Key::Char('-'));
    k[23] = (0x6D, Key::Char('-'));
    k[24] = (b'K', Key::Char('k'));
    k[25] = (b'M', Key::Char('m'));
    k[26] = (BACKSPACE, Key::Backspace);
    k[27] = (0x0D, Key::Enter);
    k[28] = (0x1B, Key::Escape);
    // The rest repeat Escape: harmless twins, never an extra key.
    k[29] = (0x1B, Key::Escape);
    k[30] = (0x1B, Key::Escape);
    k[31] = (0x1B, Key::Escape);
    k
};

pub struct Driver {
    down: [bool; 256],
    again: Instant,
    /// Every key, for the pages that take letters or a key to give away.
    all: [bool; 256],
}

impl Default for Driver {
    fn default() -> Driver {
        Driver { down: [true; 256], again: Instant::now(), all: [true; 256] }
    }
}

impl Driver {
    /// Feeds the number field while it is open; always keeps up with what is
    /// held, so a key down before it opened never types.
    pub fn keys(&mut self, deck: &mut Deck, menu: &mut Menu, b: &mut dyn Backend, focused: bool) -> bool {
        let mut changed = false;
        changed |= self.page_keys(deck, menu, focused);
        let mut seen = [false; 256];
        for (vk, key) in KEYS {
            if std::mem::replace(&mut seen[vk as usize], true) {
                continue;
            }
            let now = poll::down(vk);
            let was = std::mem::replace(&mut self.down[vk as usize], now);
            let mut hit = now && !was;
            if vk == BACKSPACE && now {
                if hit {
                    self.again = Instant::now() + Duration::from_millis(400);
                } else if Instant::now() >= self.again {
                    self.again = Instant::now() + Duration::from_millis(45);
                    hit = true;
                }
            }
            if hit && focused && deck.edit.is_some() {
                changed |= deck.key(menu, b, key);
            }
        }
        changed
    }

    /// Keys for a page of ours: a name or a search being typed, the key
    /// somebody wants to give away, or H for a favourite.
    fn page_keys(&mut self, deck: &mut Deck, menu: &Menu, focused: bool) -> bool {
        if !menu.is_open() || deck.board(menu).is_none() {
            self.all = [true; 256];
            return false;
        }
        let shift = poll::down(0x10);
        let ctrl = poll::down(0x11);
        let mut changed = false;
        for vk in 5..=0xDFu8 {
            // Left and right Shift are told by the one name for both.
            if matches!(vk, 0xA0..=0xA5 | 0x07 | 0x0E | 0x0F) {
                continue;
            }
            let now = poll::down(vk);
            let hit = now && !std::mem::replace(&mut self.all[usize::from(vk)], now);
            if !hit || !focused {
                continue;
            }
            if deck.waits_for_key() {
                deck.caught(vk);
            } else if deck.board_types() {
                let c = match vk {
                    b'A'..=b'Z' if !ctrl => Key::Char(if shift { vk as char } else { vk.to_ascii_lowercase() as char }),
                    b'0'..=b'9' if !shift => Key::Char(vk as char),
                    0x60..=0x69 => Key::Char((b'0' + vk - 0x60) as char),
                    0x20 => Key::Char(' '),
                    0xBD | 0x6D => Key::Char('-'),
                    BACKSPACE => Key::Backspace,
                    0x0D => Key::Enter,
                    0x1B => Key::Escape,
                    _ => continue,
                };
                deck.board_key(c);
            } else if vk == b'H' && deck.board(menu) == Some(super::board::Board::Emotes) {
                deck.board_star(menu);
            } else {
                continue;
            }
            changed = true;
        }
        changed
    }

    /// The mouse, while the menu is open.
    pub fn mouse(&mut self, deck: &mut Deck, menu: &mut Menu, b: &mut dyn Backend, scale: f32) -> bool {
        let (Some((cx, cy)), Some((x0, y0, x1, y1))) = (poll::cursor_pos(), knobs::game_rect()) else {
            deck.release(menu);
            return false;
        };
        deck.set_area((x1 - x0) as f32 / scale, (y1 - y0) as f32 / scale);
        let inside = cx >= x0 && cy >= y0 && cx < x1 && cy < y1;
        if !inside && deck.drag.is_none() {
            deck.release(menu);
            knobs::take_wheel();
            return deck.needs_paint();
        }
        // The hook's view first: presses it keeps from the game never reach
        // the key state.
        let held = |bit: u8, vk: u8| knobs::ll_button(bit).unwrap_or_else(|| poll::down(vk));
        deck.pointer(menu, b, Pointer {
            x: (cx - x0) as f32 / scale,
            y: (cy - y0) as f32 / scale,
            left: held(0, 0x01),
            right: held(1, 0x02),
            middle: held(2, 0x04),
            ours: inside && knobs::title_under_mouse(),
            wheel: knobs::take_wheel(),
        })
    }
}

/// The pads' own buttons, and who is being used: called before the directions.
pub fn pads(deck: &mut Deck, menu: &mut Menu, b: &mut dyn Backend) -> bool {
    let changed = deck.pad(menu, b, pad::sample());
    if deck.using.is_some() && poll::held_keys().next().is_some() {
        deck.mouse_again();
        return true;
    }
    changed
}

/// A navigation key from the keyboard or a pad. While a number is typed the
/// keys are the field's; a pad, which cannot type, can still leave it.
pub fn navigate(deck: &mut Deck, menu: &mut Menu, b: &mut dyn Backend, input: Input, was_editing: bool) -> bool {
    if deck.using.is_some()
        && let Some(changed) = deck.pad_input(menu, b, input)
    {
        return changed;
    }
    if was_editing && input != Input::Toggle {
        return false;
    }
    if menu.is_open()
        && let Some(changed) = deck.board_input(menu, input)
    {
        return changed;
    }
    if input == Input::Select
        && menu.is_open()
        && !menu.entry_renaming()
        && let Some(changed) = deck.enter(menu, b, deck.using.is_none())
    {
        return changed;
    }
    menu.handle(input, b)
}

static BODY_LOOK_START: std::sync::Mutex<Option<(i32, i32)>> = std::sync::Mutex::new(None);

/// Starts camera orbiting from a drag outside the menu on body pages: saves the
/// pointer coordinates and lets raw mouse deltas reach the game camera without
/// passing any mouse button clicks.
pub fn begin_body_look() {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;
    let mut p = POINT { x: 0, y: 0 };
    let here = (unsafe { GetCursorPos(&mut p) } != 0).then_some((p.x, p.y));
    *BODY_LOOK_START.lock().unwrap_or_else(|e| e.into_inner()) = here;
    knobs::set_body_looking(true);
}

/// Ends body camera orbiting, unclips the cursor, and returns it to where the
/// drag began.
pub fn end_body_look() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{ClipCursor, SetCursorPos};
    let start = BODY_LOOK_START.lock().unwrap_or_else(|e| e.into_inner()).take();
    if knobs::body_looking() || start.is_some() {
        knobs::set_body_looking(false);
        unsafe {
            ClipCursor(std::ptr::null());
            if let Some((x, y)) = start {
                SetCursorPos(x, y);
            }
        }
    }
}
