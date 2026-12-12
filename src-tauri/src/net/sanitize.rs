//! Cleans text received from the network (mDNS, `hello`). All network input is untrusted.

/// Strip control characters & text-direction formatting (bidi overrides, used to spoof names),
/// tidy whitespace, cut to `max` characters. `None` if the result is empty.
pub fn clean(value: Option<&str>, max: usize) -> Option<String> {
    let s: String = value?
        .chars()
        .filter(|c| !c.is_control() && !is_bidi_control(*c))
        .take(max)
        .collect::<String>()
        .trim()
        .to_string();
    (!s.is_empty()).then_some(s)
}

pub fn is_bidi_control(c: char) -> bool {
    matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

#[cfg(test)]
mod tests {
    use super::clean;

    #[test]
    fn strips_and_caps() {
        assert_eq!(
            clean(Some("  a\u{1b}b\u{202e}c  "), 10).as_deref(),
            Some("abc")
        );
        assert_eq!(clean(Some("abcdef"), 3).as_deref(), Some("abc"));
        assert_eq!(clean(Some(" \n\t "), 3), None);
        assert_eq!(clean(None, 3), None);
    }
}
