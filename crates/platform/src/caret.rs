//! Where somebody is writing in another window, so that what is offered for that place opens next to it and not on it.
use crate::util::hwnd;
use crate::wins::{class, hung};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::*;

/// A part of the desktop in pixels: `left, top, right, bottom`.
pub type Area = (i32, i32, i32, i32);

/// A field up to this height, in units of the interface, is kept clear as a whole. In a larger one only the line with the caret is.
const FIELD: i32 = 160;
/// How long a program may take to say where its field is, in milliseconds.
const PATIENCE: u32 = 200;

/// The part of the desktop that somebody looks at while writing in that window. `None` if it does not tell. The other program
/// is asked and may take its time, so this is not for the thread with the windows.
pub fn find(window: isize) -> Option<Area> {
    let h = hwnd(window);
    if hung(window) {
        return None;
    }
    let mut i = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetGUIThreadInfo(GetWindowThreadProcessId(h, None), &mut i) };
    let (all, most) = (area(h)?, FIELD * unsafe { GetDpiForWindow(h) }.max(96) as i32 / 96);
    let seen = |a: &Area| a.3 > a.1 && a.2 >= a.0 && within(*a, all);
    let focus = if i.hwndFocus.is_invalid() { h } else { i.hwndFocus };
    let caret = drawn(i.hwndCaret, i.rcCaret).filter(seen).or_else(|| told(focus).filter(seen));
    let field = (focus != h).then(|| area(focus)).flatten().filter(seen);
    // A browser that is asked for more begins to describe all of its pages, and gets slow.
    let browser = || ["Chrome_WidgetWin", "Mozilla"].iter().any(|c| class(h).starts_with(c));
    keep_clear(caret, field, most).or_else(|| keep_clear(None, (!browser()).then(focused).flatten().filter(seen), most))
}

/// The line that is written on, and the field around it if that is no higher than `most`.
fn keep_clear(caret: Option<Area>, field: Option<Area>, most: i32) -> Option<Area> {
    let field = field.filter(|f| f.3 - f.1 <= most);
    match (caret, field) {
        (Some(c), Some(f)) if within(c, f) => Some((c.0, c.1.min(f.1), c.2, c.3.max(f.3))),
        (Some(c), _) => Some(c),
        (None, f) => f,
    }
}
/// Whether the middle of `a` is in `b`.
fn within(a: Area, b: Area) -> bool {
    let (x, y) = ((a.0 + a.2) / 2, (a.1 + a.3) / 2);
    (b.0..=b.2).contains(&x) && (b.1..=b.3).contains(&y)
}
fn area(h: HWND) -> Option<Area> {
    let mut r = RECT::default();
    unsafe { GetWindowRect(h, &mut r) }.ok()?;
    Some((r.left, r.top, r.right, r.bottom))
}
/// The caret that Windows draws for a program.
fn drawn(h: HWND, r: RECT) -> Option<Area> {
    let on_desktop = |x, y| {
        let mut p = POINT { x, y };
        unsafe { ClientToScreen(h, &mut p) }.as_bool().then_some(p)
    };
    let (a, b) = (on_desktop(r.left, r.top)?, on_desktop(r.right, r.bottom)?);
    Some((a.x, a.y, b.x, b.y))
}
/// Browsers draw their own and tell screen readers where it is.
fn told(h: HWND) -> Option<Area> {
    let (mut x, mut y, mut w, mut d) = (0, 0, 0, 0);
    unsafe {
        let mut p = std::ptr::null_mut();
        AccessibleObjectFromWindow(h, OBJID_CARET.0 as u32, &IAccessible::IID, &mut p).ok()?;
        if p.is_null() {
            return None;
        }
        IAccessible::from_raw(p).accLocation(&mut x, &mut y, &mut w, &mut d, &VARIANT::from(0i32)).ok()?;
    }
    Some((x, y, x + w, y + d))
}
/// The field with the keyboard. Newer programs have one window for all of theirs.
fn focused() -> Option<Area> {
    let r = unsafe {
        let all: IUIAutomation2 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).ok()?;
        let _ = all.SetConnectionTimeout(PATIENCE);
        let _ = all.SetTransactionTimeout(PATIENCE);
        let on = all.GetFocusedElement().ok()?;
        // A button or a file in a list is no place to write in.
        if ![UIA_EditControlTypeId, UIA_ComboBoxControlTypeId, UIA_DocumentControlTypeId].contains(&on.CurrentControlType().ok()?) {
            return None;
        }
        on.CurrentBoundingRectangle().ok()?
    };
    Some((r.left, r.top, r.right, r.bottom))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_small_field_is_kept_clear_and_a_page_only_where_it_is_written_on() {
        let caret = (300, 210, 301, 228);
        assert_eq!(keep_clear(Some(caret), Some((100, 200, 600, 240)), 160), Some((300, 200, 301, 240)));
        assert_eq!(keep_clear(Some(caret), Some((0, 0, 1900, 1000)), 160), Some(caret));
        assert_eq!(keep_clear(Some(caret), Some((100, 500, 600, 540)), 160), Some(caret), "that is another field");
        assert_eq!(keep_clear(None, Some((100, 200, 600, 240)), 160), Some((100, 200, 600, 240)));
        assert_eq!(keep_clear(None, Some((0, 0, 1900, 1000)), 160), None);
        assert_eq!(keep_clear(None, None, 160), None);
    }
    #[test]
    fn a_window_that_is_gone_tells_nothing() {
        assert_eq!(find(0), None);
    }
}
