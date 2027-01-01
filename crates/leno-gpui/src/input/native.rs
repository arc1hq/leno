use super::{
    Access, Editor,
    document::{Document, Replacement},
    layout::Drawn,
};
use gpui::{Bounds, Context, EntityInputHandler, Pixels, Point, UTF16Selection, Window};
use std::ops::Range;

impl Editor {
    fn fragments(&self, range: Range<usize>) -> Vec<Bounds<Pixels>> {
        let bytes = self.document.bytes(range);
        let upstream = self.upstream && bytes.start == self.document.head();
        self.layout.as_ref().map_or_else(Vec::new, |layout| {
            layout.fragments(&bytes, upstream).collect()
        })
    }
}

impl EntityInputHandler for Editor {
    fn accepts_text_input(&self, _: &mut Window, _: &mut Context<Self>) -> bool {
        self.access == Access::Editable
    }

    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.document.text().encode_utf16().count())
    }

    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let bytes = self.document.bytes(range);
        *adjusted = Some(self.document.utf16(bytes.clone()));
        let text = &self.document.text()[bytes];
        Some(if self.is_masked() {
            Drawn::units(text)
        } else {
            text.to_owned()
        })
    }

    fn selected_text_range(
        &mut self,
        ignore_disabled: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        if ignore_disabled && self.access != Access::Editable {
            return None;
        }
        let selected = self.document.selection();
        Some(UTF16Selection {
            reversed: self.document.head() < selected.end,
            range: self.document.utf16(selected),
        })
    }

    fn set_selected_text_range(
        &mut self,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.access != Access::Disabled {
            self.edit(window, cx, |doc| doc.select(doc.bytes(range)));
        }
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.document
            .marked()
            .map(|marked| self.document.utf16(marked))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_composing() {
            self.edit(window, cx, Document::commit);
        }
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.access == Access::Editable {
            self.edit(window, cx, |doc| {
                doc.replace(range.map(|r| doc.bytes(r)), text, Replacement::Commit);
            });
        }
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selection: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.access == Access::Editable {
            self.edit(window, cx, |doc| {
                doc.replace(
                    range.map(|r| doc.bytes(r)),
                    text,
                    Replacement::Preedit(selection),
                );
            });
        }
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        self.fragments(range).into_iter().next()
    }

    fn selection_bounds_for_range(
        &mut self,
        range: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Vec<Bounds<Pixels>> {
        self.fragments(range)
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let layout = self.layout.as_ref()?;
        let index = layout.hit(&self.document, point).index;
        Some(self.document.utf16(index..index).start)
    }
}
