// SPDX-License-Identifier: MIT
//! The fronts: one file's text calls over its program's [`Easel`], the
//! settings [`TextState`] keeps beside it, and its [`Windows`], each answering
//! in the file's numbers with one `imp.call` line.
//!
//! A line equals the layer's less `from` and `tid`, handles apart.
//!
//! A front reached while the easel's state is lent out changes nothing: one
//! `draw.frozen` line, and the answer each front's doc names. A context is a
//! handle the easel holds a font slot for, which every context it makes has.

use draw::easel::{Back, Easel};
use draw::front::Windows;
use window::Numbers;

use crate::state::{OPAQUE, Settings, TRANSPARENT, TextState};
use crate::table::Row;

/// `CLR_INVALID`: a colour setter's failure.
const CLR_INVALID: u32 = 0xffff_ffff;
/// `SetTextCharacterExtra`'s failure, `0x80000000`.
const EXTRA_INVALID: u32 = 0x8000_0000;

/// One file's text calls: its row, its program's easel and text, and its
/// windows.
pub struct Front<'e, B, W> {
    file: &'static Row,
    easel: &'e Easel<B>,
    text: &'e TextState,
    windows: &'e W,
    from: Option<u32>,
}

impl<'e, B: Back, W: Windows> Front<'e, B, W> {
    pub const fn new(
        file: &'static Row,
        easel: &'e Easel<B>,
        text: &'e TextState,
        windows: &'e W,
    ) -> Self {
        Self {
            file,
            easel,
            text,
            windows,
            from: None,
        }
    }

    /// The same front, its lines naming `from`, the address the call returns
    /// to, as the layer's own lines do. A desk has no caller to name.
    #[must_use]
    pub const fn from(mut self, from: u32) -> Self {
        self.from = Some(from);
        self
    }

    /// Whether the easel's state is lent out now, `answer` then being the
    /// call's whole answer; its one `draw.frozen` line written.
    fn frozen(&self, call: &str, answer: u32) -> bool {
        let held = self.easel.held();
        if held {
            let v = oxide_trace::__shown!(answer);
            self.windows.quiet(|| {
                log::warn!(c = call, v:% = v, by = "draw-text"; "draw.frozen");
            });
        }
        held
    }

    /// Whether `dc` is a context the easel holds.
    fn is_context(&self, dc: u32) -> bool {
        self.easel.font(dc).is_some()
    }

    /// Writes the call's one line: `o` only when the call wrote, as the
    /// layer's lines show it.
    fn line(&self, call: &str, arguments: &[u32], wrote: &[u32], answer: u32) {
        let (a, o) = (Numbers(arguments), Numbers(wrote));
        let v = oxide_trace::__shown!(answer);
        self.windows.quiet(|| match (wrote.is_empty(), self.from) {
            (true, None) => log::debug!(c = call, a:% = a, v:% = v, by = "draw-text"; "imp.call"),
            (false, None) => {
                log::debug!(c = call, a:% = a, o:% = o, v:% = v, by = "draw-text"; "imp.call");
            }
            (true, Some(from)) => {
                let from = oxide_trace::__shown!(from);
                log::debug!(c = call, a:% = a, v:% = v, from:% = from, by = "draw-text"; "imp.call");
            }
            (false, Some(from)) => {
                let from = oxide_trace::__shown!(from);
                log::debug!(c = call, a:% = a, o:% = o, v:% = v, from:% = from, by = "draw-text"; "imp.call");
            }
        });
    }

    /// One setter: the value before, kept and answered; `failed` for no such
    /// context or a value not `valid`, nothing set. `field` is the setting it
    /// reads and writes.
    fn setter(
        &self,
        call: &str,
        dc: u32,
        value: u32,
        valid: bool,
        failed: u32,
        field: fn(&mut Settings) -> &mut u32,
    ) -> u32 {
        let old = *field(&mut self.text.settings(dc));
        if self.frozen(call, old) {
            return old;
        }
        let answer = if valid && self.is_context(dc) {
            self.text.change(dc, |settings| *field(settings) = value);
            old
        } else {
            failed
        };
        self.line(call, &[dc, value], &[], answer);
        answer
    }

    /// `SetTextColor`: the colour before, as given; `CLR_INVALID` for no such
    /// context. A colour becomes an index only when text is drawn, through
    /// the colours the context's pixels read through then.
    #[must_use]
    pub fn set_text_color(&self, dc: u32, color: u32) -> u32 {
        let call = self.file.calls.set_text_color;
        self.setter(call, dc, color, true, CLR_INVALID, |s| &mut s.color)
    }

    /// `SetBkColor`: the background before, as given; `CLR_INVALID` for no
    /// such context. It fills behind text drawn `OPAQUE`, and the rectangle
    /// `ExtTextOutA`'s `ETO_OPAQUE` names.
    #[must_use]
    pub fn set_bk_color(&self, dc: u32, color: u32) -> u32 {
        let call = self.file.calls.set_bk_color;
        self.setter(call, dc, color, true, CLR_INVALID, |s| &mut s.background)
    }

    /// `SetBkMode`: the mode before, `TRANSPARENT` 1 or `OPAQUE` 2; 0 for no
    /// such context or a mode not 1 or 2.
    #[must_use]
    pub fn set_bk_mode(&self, dc: u32, mode: u32) -> u32 {
        let call = self.file.calls.set_bk_mode;
        let valid = mode == TRANSPARENT || mode == OPAQUE;
        self.setter(call, dc, mode, valid, 0, |s| &mut s.mode)
    }

    /// `SetTextCharacterExtra`: the extra before, the pixels added after each
    /// character as the text is measured and drawn; `0x80000000` for no such
    /// context.
    #[must_use]
    pub fn set_text_character_extra(&self, dc: u32, extra: u32) -> u32 {
        let call = self.file.calls.set_text_character_extra;
        self.setter(call, dc, extra, true, EXTRA_INVALID, |s| &mut s.extra)
    }
}
