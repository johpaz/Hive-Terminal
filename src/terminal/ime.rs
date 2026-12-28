//! Text input on macOS and Windows, where the system turns keys into text: accents
//! (´ and then a), AltGr or Option symbols such as @ and {}, and Asian languages.
use super::Session;
use gpui::*;
use std::ops::Range;

/// Whether the key writes text. The rest, such as arrows, Ctrl+C or Alt+B, become
/// escape sequences.
pub fn composes(k: &Keystroke) -> bool {
    let m = &k.modifiers;
    if k.key.chars().count() != 1 || m.platform {
        return false;
    }
    if cfg!(target_os = "macos") {
        // Option writes the third symbol of each key.
        !m.control
    } else {
        // AltGr arrives as Ctrl+Alt, with a symbol only if the key has one.
        m.control == m.alt && (!m.alt || k.key_char.is_some())
    }
}
/// Receives the text while the terminal has the focus. Call it when painting.
pub fn listen(session: &Entity<Session>, w: &mut Window, cx: &App) {
    let focus = session.read(cx).focus.clone();
    w.handle_input(&focus, Input(session.clone()), cx);
}
struct Input(Entity<Session>);
impl InputHandler for Input {
    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut App,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: 0..0,
            reversed: false,
        })
    }
    fn marked_text_range(&mut self, _: &mut Window, cx: &mut App) -> Option<Range<usize>> {
        let len = self.0.read(cx).marked.encode_utf16().count();
        (len > 0).then_some(0..len)
    }
    fn text_for_range(
        &mut self,
        _: Range<usize>,
        _: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut App,
    ) -> Option<String> {
        None
    }
    fn replace_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut App,
    ) {
        self.0.update(cx, |s, cx| {
            s.marked.clear();
            if !text.is_empty() {
                s.send_input(text.as_bytes().to_vec(), cx);
            }
        });
    }
    fn replace_and_mark_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        _: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut App,
    ) {
        self.0.update(cx, |s, _| s.marked = text.to_owned());
    }
    fn unmark_text(&mut self, _: &mut Window, cx: &mut App) {
        self.0.update(cx, |s, _| s.marked.clear());
    }
    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        _: &mut Window,
        cx: &mut App,
    ) -> Option<Bounds<Pixels>> {
        // The system shows its suggestions next to the cursor.
        let s = self.0.read(cx);
        let cursor = s.term.grid().cursor.point;
        Some(Bounds::new(
            s.origin + s.metrics.offset(cursor.column.0, cursor.line.0),
            super::size_px(s.metrics.width, s.metrics.height),
        ))
    }
    fn character_index_for_point(
        &mut self,
        _: Point<Pixels>,
        _: &mut Window,
        _: &mut App,
    ) -> Option<usize> {
        None
    }
    /// Holding a key repeats it instead of offering accents.
    fn apple_press_and_hold_enabled(&mut self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::composes;
    use gpui::Keystroke;
    #[test]
    fn only_text_goes_to_the_system() {
        let key = |source: &str| Keystroke::parse(source).unwrap();
        assert!(composes(&key("a")) && composes(&key("shift-a")) && composes(&key("´")));
        for other in ["enter", "up", "ctrl-c", "cmd-v", "space", "ctrl-alt-x"] {
            assert!(!composes(&key(other)), "{other}");
        }
        assert_eq!(composes(&key("alt-2")), cfg!(target_os = "macos"));
        let mut altgr = key("ctrl-alt-2");
        altgr.key_char = Some("@".into());
        assert_eq!(composes(&altgr), cfg!(windows));
    }
}
