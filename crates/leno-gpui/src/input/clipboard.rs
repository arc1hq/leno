use gpui::ClipboardItem;
use leno::behavior::token_text::TokenText;

/// Starts what we write beside the text, which other apps may use as well.
const MARK: &str = "leno-tokens:";

/// Other apps paste the labels.
pub(super) fn write(value: &TokenText) -> ClipboardItem {
    if value.tokens().next().is_none() {
        return ClipboardItem::new_string(value.text().to_owned());
    }
    let tokens = format!("{MARK}{}", value.encode());
    ClipboardItem::new_string_with_metadata(value.label(), tokens)
}

pub(super) fn read(item: &ClipboardItem, tokens: bool) -> Option<TokenText> {
    let held = item.metadata().filter(|_| tokens);
    if let Some(held) = held.and_then(|held| held.strip_prefix(MARK)) {
        return Some(TokenText::decode(held));
    }
    item.text().map(|text| TokenText::from(text.as_str()))
}
