//! The vi (copy) mode of a terminal pane: which command each key means.
//! Pure: the app turns a keystroke into a [`Key`], feeds it to [`ViKeys`]
//! and carries out the [`Command`] on the terminal (motions, selection,
//! search, copy). Counts (`5j`), `gg` and the search prompt live here.

/// A key pressed while vi mode is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key<'a> {
    /// The key's name as the platform reports it (`"j"`, `"escape"`,
    /// `"backspace"`, `"4"` for a shifted `$` on some platforms).
    pub name: &'a str,
    /// The text the key types, when it types one (`"$"`, `"G"`); `None`
    /// for named keys and chords.
    pub text: Option<&'a str>,
    /// Ctrl is held.
    pub ctrl: bool,
}

/// Where a motion moves the vi cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    Up,
    Down,
    Left,
    Right,
    /// `0`: first column.
    LineStart,
    /// `^`: first non-blank cell of the line.
    FirstNonBlank,
    /// `$`: last column.
    LineEnd,
    /// `w` / `b` / `e`: words split at punctuation.
    WordForward,
    WordBackward,
    WordEnd,
    /// `W` / `B` / `E`: words split at whitespace only.
    BigWordForward,
    BigWordBackward,
    BigWordEnd,
    /// `H` / `M` / `L`: top, middle and bottom of the visible screen.
    ScreenTop,
    ScreenMiddle,
    ScreenBottom,
    /// `gg` / `G`: start of the scrollback, end of the output.
    Top,
    Bottom,
    /// `Ctrl+U` / `Ctrl+D`: half a screen.
    HalfPageUp,
    HalfPageDown,
    /// `Ctrl+B` / `Ctrl+F`: a whole screen.
    PageUp,
    PageDown,
    /// `%`: the matching bracket.
    Bracket,
    /// `{` / `}`: the previous / next empty line.
    ParagraphUp,
    ParagraphDown,
}

/// The shape of a selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionKind {
    /// `v`: from cell to cell.
    Char,
    /// `V`: whole lines.
    Line,
    /// `Ctrl+V`: a rectangle.
    Block,
}

/// Which way a search goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// `/`: towards the end of the output.
    Forward,
    /// `?`: towards the start of the scrollback.
    Backward,
}

impl Direction {
    /// The other way (`N` repeats a search backwards).
    pub fn reverse(self) -> Self {
        match self {
            Self::Forward => Self::Backward,
            Self::Backward => Self::Forward,
        }
    }
}

/// What a key asks the terminal to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// Nothing: a count digit, the first `g`, or a key vi mode doesn't use.
    None,
    /// Move the vi cursor `count` times (at least once).
    Move(Motion, usize),
    /// `v`, `V`, `Ctrl+V`: start a selection of this kind at the cursor;
    /// the same kind again drops it, another kind changes it.
    ToggleSelection(SelectionKind),
    /// `y`: copy the selection (the cursor's line when there is none) and
    /// leave vi mode.
    Yank,
    /// `Esc`: drop the selection, or leave vi mode when there is none.
    Escape,
    /// `q`, `i`, `Ctrl+C`: leave vi mode.
    Exit,
    /// The search prompt opened or its text changed: show it.
    SearchEdit,
    /// The search prompt closed without searching.
    SearchCancel,
    /// Search for `query` this way, from the cursor (Enter in the prompt,
    /// `n` and `N`).
    Search { query: String, direction: Direction },
}

/// The search prompt while it is open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prompt {
    pub direction: Direction,
    pub query: String,
}

/// Counts as large as this are plenty for any screen; it keeps a held
/// digit from overflowing.
const MAX_COUNT: usize = 99_999;

/// The keys typed so far in vi mode: a count, a pending `g`, the open
/// search prompt and the last search (for `n` / `N`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ViKeys {
    count: Option<usize>,
    pending_g: bool,
    prompt: Option<Prompt>,
    last_search: Option<(String, Direction)>,
}

impl ViKeys {
    /// The open search prompt, if any.
    pub fn prompt(&self) -> Option<&Prompt> {
        self.prompt.as_ref()
    }

    /// Forget everything typed but the last search: vi mode was left or
    /// entered again.
    pub fn reset(&mut self) {
        self.count = None;
        self.pending_g = false;
        self.prompt = None;
    }

    /// The command `key` means, given the keys before it.
    pub fn press(&mut self, key: Key<'_>) -> Command {
        if self.prompt.is_some() {
            return self.prompt_key(key);
        }
        let count = self.count.take();
        let pending_g = std::mem::take(&mut self.pending_g);
        let n = count.unwrap_or(1);
        let mv = |m| Command::Move(m, n);
        if key.ctrl {
            return match key.name {
                "c" => self.leave(),
                "u" => mv(Motion::HalfPageUp),
                "d" => mv(Motion::HalfPageDown),
                "b" => mv(Motion::PageUp),
                "f" => mv(Motion::PageDown),
                "v" => Command::ToggleSelection(SelectionKind::Block),
                _ => Command::None,
            };
        }
        match key.name {
            "escape" => return Command::Escape,
            "up" => return mv(Motion::Up),
            "down" => return mv(Motion::Down),
            "left" => return mv(Motion::Left),
            "right" => return mv(Motion::Right),
            "home" => return mv(Motion::LineStart),
            "end" => return mv(Motion::LineEnd),
            "pageup" => return mv(Motion::PageUp),
            "pagedown" => return mv(Motion::PageDown),
            _ => {}
        }
        let Some(text) = key.text else {
            return Command::None;
        };
        if let Some(digit) = text.chars().next().and_then(|c| c.to_digit(10))
            && text.len() == 1
            && (digit != 0 || count.is_some())
        {
            self.count = Some((count.unwrap_or(0) * 10 + digit as usize).min(MAX_COUNT));
            return Command::None;
        }
        match text {
            "g" if pending_g => mv(Motion::Top),
            "g" => {
                self.pending_g = true;
                // A count typed before the first `g` waits for the second.
                self.count = count;
                Command::None
            }
            "h" => mv(Motion::Left),
            "j" => mv(Motion::Down),
            "k" => mv(Motion::Up),
            "l" => mv(Motion::Right),
            "0" => mv(Motion::LineStart),
            "^" => mv(Motion::FirstNonBlank),
            "$" => mv(Motion::LineEnd),
            "w" => mv(Motion::WordForward),
            "b" => mv(Motion::WordBackward),
            "e" => mv(Motion::WordEnd),
            "W" => mv(Motion::BigWordForward),
            "B" => mv(Motion::BigWordBackward),
            "E" => mv(Motion::BigWordEnd),
            "H" => mv(Motion::ScreenTop),
            "M" => mv(Motion::ScreenMiddle),
            "L" => mv(Motion::ScreenBottom),
            "G" => mv(Motion::Bottom),
            "%" => mv(Motion::Bracket),
            "{" => mv(Motion::ParagraphUp),
            "}" => mv(Motion::ParagraphDown),
            "v" => Command::ToggleSelection(SelectionKind::Char),
            "V" => Command::ToggleSelection(SelectionKind::Line),
            "y" => Command::Yank,
            "q" | "i" => self.leave(),
            "/" => self.open_prompt(Direction::Forward),
            "?" => self.open_prompt(Direction::Backward),
            "n" | "N" => match &self.last_search {
                Some((query, direction)) => Command::Search {
                    query: query.clone(),
                    direction: if text == "n" {
                        *direction
                    } else {
                        direction.reverse()
                    },
                },
                None => Command::None,
            },
            _ => Command::None,
        }
    }

    fn leave(&mut self) -> Command {
        self.reset();
        Command::Exit
    }

    fn open_prompt(&mut self, direction: Direction) -> Command {
        self.prompt = Some(Prompt {
            direction,
            query: String::new(),
        });
        Command::SearchEdit
    }

    /// A key while the search prompt is open: it edits the query, Enter
    /// searches, Esc and Ctrl+C close the prompt (vi mode stays on).
    fn prompt_key(&mut self, key: Key<'_>) -> Command {
        let Some(prompt) = self.prompt.as_mut() else {
            return Command::None;
        };
        if key.ctrl {
            if key.name == "c" {
                self.prompt = None;
                return Command::SearchCancel;
            }
            return Command::None;
        }
        match key.name {
            "escape" => {
                self.prompt = None;
                Command::SearchCancel
            }
            "enter" => {
                let Prompt { direction, query } = self.prompt.take().unwrap_or(Prompt {
                    direction: Direction::Forward,
                    query: String::new(),
                });
                if query.is_empty() {
                    // An empty prompt repeats the last search, as in vi.
                    return match &self.last_search {
                        Some((last, _)) => {
                            let query = last.clone();
                            self.last_search = Some((query.clone(), direction));
                            Command::Search { query, direction }
                        }
                        None => Command::SearchCancel,
                    };
                }
                self.last_search = Some((query.clone(), direction));
                Command::Search { query, direction }
            }
            "backspace" => {
                if prompt.query.pop().is_none() {
                    self.prompt = None;
                    return Command::SearchCancel;
                }
                Command::SearchEdit
            }
            _ => match key.text {
                Some(text) if !text.chars().any(char::is_control) => {
                    prompt.query.push_str(text);
                    Command::SearchEdit
                }
                _ => Command::None,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(t: &str) -> Key<'_> {
        Key {
            name: t,
            text: Some(t),
            ctrl: false,
        }
    }

    fn named(name: &str) -> Key<'_> {
        Key {
            name,
            text: None,
            ctrl: false,
        }
    }

    fn ctrl(name: &str) -> Key<'_> {
        Key {
            name,
            text: None,
            ctrl: true,
        }
    }

    fn typed(vi: &mut ViKeys, keys: &str) -> Vec<Command> {
        keys.chars()
            .map(|c| {
                let s = c.to_string();
                vi.press(text(&s))
            })
            .collect()
    }

    #[test]
    fn hjkl_and_arrows_move_one_cell() {
        let mut vi = ViKeys::default();
        assert_eq!(vi.press(text("h")), Command::Move(Motion::Left, 1));
        assert_eq!(vi.press(text("j")), Command::Move(Motion::Down, 1));
        assert_eq!(vi.press(text("k")), Command::Move(Motion::Up, 1));
        assert_eq!(vi.press(text("l")), Command::Move(Motion::Right, 1));
        assert_eq!(vi.press(named("up")), Command::Move(Motion::Up, 1));
        assert_eq!(vi.press(named("left")), Command::Move(Motion::Left, 1));
    }

    #[test]
    fn a_count_repeats_the_next_motion_once() {
        let mut vi = ViKeys::default();
        assert_eq!(
            typed(&mut vi, "12j"),
            [
                Command::None,
                Command::None,
                Command::Move(Motion::Down, 12)
            ]
        );
        assert_eq!(vi.press(text("j")), Command::Move(Motion::Down, 1));
    }

    #[test]
    fn zero_is_line_start_unless_it_continues_a_count() {
        let mut vi = ViKeys::default();
        assert_eq!(vi.press(text("0")), Command::Move(Motion::LineStart, 1));
        assert_eq!(
            typed(&mut vi, "10k"),
            [Command::None, Command::None, Command::Move(Motion::Up, 10)]
        );
    }

    #[test]
    fn a_held_digit_never_overflows_the_count() {
        let mut vi = ViKeys::default();
        for _ in 0..40 {
            vi.press(text("9"));
        }
        assert_eq!(vi.press(text("j")), Command::Move(Motion::Down, MAX_COUNT));
    }

    #[test]
    fn gg_goes_to_the_top_and_g_alone_waits() {
        let mut vi = ViKeys::default();
        assert_eq!(vi.press(text("g")), Command::None);
        assert_eq!(vi.press(text("g")), Command::Move(Motion::Top, 1));
        assert_eq!(vi.press(text("G")), Command::Move(Motion::Bottom, 1));
        // Another key after one `g` drops it: the next `g` waits again.
        assert_eq!(
            typed(&mut vi, "gjg"),
            [Command::None, Command::Move(Motion::Down, 1), Command::None]
        );
    }

    #[test]
    fn line_word_and_screen_motions() {
        let mut vi = ViKeys::default();
        let cases = [
            ("$", Motion::LineEnd),
            ("^", Motion::FirstNonBlank),
            ("w", Motion::WordForward),
            ("b", Motion::WordBackward),
            ("e", Motion::WordEnd),
            ("W", Motion::BigWordForward),
            ("B", Motion::BigWordBackward),
            ("E", Motion::BigWordEnd),
            ("H", Motion::ScreenTop),
            ("M", Motion::ScreenMiddle),
            ("L", Motion::ScreenBottom),
            ("%", Motion::Bracket),
            ("{", Motion::ParagraphUp),
            ("}", Motion::ParagraphDown),
        ];
        for (key, motion) in cases {
            assert_eq!(vi.press(text(key)), Command::Move(motion, 1), "{key}");
        }
        assert_eq!(vi.press(named("home")), Command::Move(Motion::LineStart, 1));
        assert_eq!(vi.press(named("end")), Command::Move(Motion::LineEnd, 1));
    }

    #[test]
    fn ctrl_chords_page_and_select_a_block() {
        let mut vi = ViKeys::default();
        assert_eq!(vi.press(ctrl("u")), Command::Move(Motion::HalfPageUp, 1));
        assert_eq!(vi.press(ctrl("d")), Command::Move(Motion::HalfPageDown, 1));
        assert_eq!(vi.press(ctrl("b")), Command::Move(Motion::PageUp, 1));
        assert_eq!(vi.press(ctrl("f")), Command::Move(Motion::PageDown, 1));
        assert_eq!(
            vi.press(ctrl("v")),
            Command::ToggleSelection(SelectionKind::Block)
        );
        assert_eq!(vi.press(ctrl("x")), Command::None);
    }

    #[test]
    fn v_and_shift_v_toggle_selections_and_y_yanks() {
        let mut vi = ViKeys::default();
        assert_eq!(
            vi.press(text("v")),
            Command::ToggleSelection(SelectionKind::Char)
        );
        assert_eq!(
            vi.press(text("V")),
            Command::ToggleSelection(SelectionKind::Line)
        );
        assert_eq!(vi.press(text("y")), Command::Yank);
    }

    #[test]
    fn escape_q_i_and_ctrl_c_leave_and_drop_a_pending_count() {
        let mut vi = ViKeys::default();
        assert_eq!(vi.press(named("escape")), Command::Escape);
        assert_eq!(vi.press(text("q")), Command::Exit);
        assert_eq!(vi.press(text("i")), Command::Exit);
        vi.press(text("5"));
        assert_eq!(vi.press(ctrl("c")), Command::Exit);
        assert_eq!(vi.press(text("j")), Command::Move(Motion::Down, 1));
    }

    #[test]
    fn unknown_keys_do_nothing() {
        let mut vi = ViKeys::default();
        assert_eq!(vi.press(text("z")), Command::None);
        assert_eq!(vi.press(named("f5")), Command::None);
        assert_eq!(vi.press(named("enter")), Command::None);
    }

    #[test]
    fn slash_types_a_query_and_enter_searches_forward() {
        let mut vi = ViKeys::default();
        assert_eq!(vi.press(text("/")), Command::SearchEdit);
        assert_eq!(
            vi.prompt(),
            Some(&Prompt {
                direction: Direction::Forward,
                query: String::new()
            })
        );
        // Keys that move or exit outside the prompt are text inside it.
        assert_eq!(
            typed(&mut vi, "jq"),
            [Command::SearchEdit, Command::SearchEdit]
        );
        assert_eq!(vi.prompt().map(|p| p.query.as_str()), Some("jq"));
        assert_eq!(
            vi.press(named("enter")),
            Command::Search {
                query: "jq".into(),
                direction: Direction::Forward
            }
        );
        assert_eq!(vi.prompt(), None);
    }

    #[test]
    fn n_repeats_the_last_search_and_shift_n_reverses_it() {
        let mut vi = ViKeys::default();
        assert_eq!(vi.press(text("n")), Command::None, "no search yet");
        vi.press(text("?"));
        typed(&mut vi, "err");
        assert_eq!(
            vi.press(named("enter")),
            Command::Search {
                query: "err".into(),
                direction: Direction::Backward
            }
        );
        assert_eq!(
            vi.press(text("n")),
            Command::Search {
                query: "err".into(),
                direction: Direction::Backward
            }
        );
        assert_eq!(
            vi.press(text("N")),
            Command::Search {
                query: "err".into(),
                direction: Direction::Forward
            }
        );
    }

    #[test]
    fn backspace_edits_the_query_and_closes_an_empty_prompt() {
        let mut vi = ViKeys::default();
        vi.press(text("/"));
        typed(&mut vi, "ab");
        assert_eq!(vi.press(named("backspace")), Command::SearchEdit);
        assert_eq!(vi.prompt().map(|p| p.query.as_str()), Some("a"));
        assert_eq!(vi.press(named("backspace")), Command::SearchEdit);
        assert_eq!(vi.press(named("backspace")), Command::SearchCancel);
        assert_eq!(vi.prompt(), None);
    }

    #[test]
    fn escape_and_ctrl_c_close_the_prompt_but_stay_in_vi_mode() {
        let mut vi = ViKeys::default();
        vi.press(text("/"));
        assert_eq!(vi.press(named("escape")), Command::SearchCancel);
        assert_eq!(vi.prompt(), None);
        vi.press(text("/"));
        assert_eq!(vi.press(ctrl("c")), Command::SearchCancel);
        assert_eq!(vi.press(text("j")), Command::Move(Motion::Down, 1));
    }

    #[test]
    fn an_empty_query_repeats_the_last_search_or_cancels() {
        let mut vi = ViKeys::default();
        vi.press(text("/"));
        assert_eq!(vi.press(named("enter")), Command::SearchCancel);
        vi.press(text("/"));
        typed(&mut vi, "ok");
        vi.press(named("enter"));
        vi.press(text("?"));
        assert_eq!(
            vi.press(named("enter")),
            Command::Search {
                query: "ok".into(),
                direction: Direction::Backward
            }
        );
    }

    #[test]
    fn reset_keeps_the_last_search_only() {
        let mut vi = ViKeys::default();
        vi.press(text("/"));
        typed(&mut vi, "x");
        vi.press(named("enter"));
        vi.press(text("3"));
        vi.press(text("/"));
        vi.reset();
        assert_eq!(vi.prompt(), None);
        assert_eq!(
            vi.press(text("n")),
            Command::Search {
                query: "x".into(),
                direction: Direction::Forward
            }
        );
        assert_eq!(vi.press(text("j")), Command::Move(Motion::Down, 1));
    }
}
