use crate::{abort_now, check_correctness, sealed::Sealed, SpanRange};
use proc_macro2::Span;
use proc_macro2::TokenStream;

use quote::{quote_spanned, ToTokens};

/// Represents a diagnostic level
///
/// # Warnings
///
/// Warnings are ignored on stable/beta
#[derive(Debug, PartialEq)]
#[non_exhaustive]
pub enum Level {
    Error,
    Warning,
}

/// Represents a single diagnostic message
#[derive(Debug)]
#[must_use = "A diagnostic does nothing unless emitted"]
pub struct Diagnostic {
    pub(crate) level: Level,
    pub(crate) span_range: SpanRange,
    pub(crate) msg: String,
    pub(crate) suggestions: Vec<(SuggestionKind, String, Option<SpanRange>)>,
    pub(crate) children: Vec<(SpanRange, String)>,
}

/// A collection of methods that do not exist in `proc_macro::Diagnostic`
/// but still useful to have around.
///
/// This trait is sealed and cannot be implemented outside of `proc_macro_error`.
pub trait DiagnosticExt: Sealed {
    /// Create a new diagnostic message that points to the `span_range`.
    ///
    /// This function is the same as `Diagnostic::spanned` but produces considerably
    /// better error messages for multi-token spans on stable.
    fn spanned_range(span_range: SpanRange, level: Level, message: String) -> Self;

    /// Add another error message to self such that it will be emitted right after
    /// the main message.
    ///
    /// This function is the same as `Diagnostic::span_error` but produces considerably
    /// better error messages for multi-token spans on stable.
    #[must_use]
    fn span_range_error(self, span_range: SpanRange, msg: String) -> Self;

    /// Attach a "help" note to your main message, the note will have it's own span on nightly.
    ///
    /// This function is the same as `Diagnostic::span_help` but produces considerably
    /// better error messages for multi-token spans on stable.
    ///
    /// # Span
    ///
    /// The span is ignored on stable, the note effectively inherits its parent's (main message) span
    #[must_use]
    fn span_range_help(self, span_range: SpanRange, msg: String) -> Self;

    /// Attach a note to your main message, the note will have it's own span on nightly.
    ///
    /// This function is the same as `Diagnostic::span_note` but produces considerably
    /// better error messages for multi-token spans on stable.
    ///
    /// # Span
    ///
    /// The span is ignored on stable, the note effectively inherits its parent's (main message) span
    #[must_use]
    fn span_range_note(self, span_range: SpanRange, msg: String) -> Self;
}

impl DiagnosticExt for Diagnostic {
    fn spanned_range(span_range: SpanRange, level: Level, message: String) -> Self {
        Diagnostic {
            level,
            span_range,
            msg: message,
            suggestions: vec![],
            children: vec![],
        }
    }

    fn span_range_error(mut self, span_range: SpanRange, msg: String) -> Self {
        self.children.push((span_range, msg));
        self
    }

    fn span_range_help(mut self, span_range: SpanRange, msg: String) -> Self {
        self.suggestions
            .push((SuggestionKind::Help, msg, Some(span_range)));
        self
    }

    fn span_range_note(mut self, span_range: SpanRange, msg: String) -> Self {
        self.suggestions
            .push((SuggestionKind::Note, msg, Some(span_range)));
        self
    }
}

impl Diagnostic {
    /// Create a new diagnostic message that points to `Span::call_site()`
    pub fn new(level: Level, message: String) -> Self {
        Diagnostic::spanned(Span::call_site(), level, message)
    }

    /// Create a new diagnostic message that points to the `span`
    pub fn spanned(span: Span, level: Level, message: String) -> Self {
        Diagnostic::spanned_range(
            SpanRange {
                first: span,
                last: span,
            },
            level,
            message,
        )
    }

    /// Add another error message to self such that it will be emitted right after
    /// the main message.
    pub fn span_error(self, span: Span, msg: String) -> Self {
        self.span_range_error(
            SpanRange {
                first: span,
                last: span,
            },
            msg,
        )
    }

    /// Attach a "help" note to your main message, the note will have it's own span on nightly.
    ///
    /// # Span
    ///
    /// The span is ignored on stable, the note effectively inherits its parent's (main message) span
    pub fn span_help(self, span: Span, msg: String) -> Self {
        self.span_range_help(
            SpanRange {
                first: span,
                last: span,
            },
            msg,
        )
    }

    /// Attach a "help" note to your main message.
    pub fn help(mut self, msg: String) -> Self {
        self.suggestions.push((SuggestionKind::Help, msg, None));
        self
    }

    /// Attach a note to your main message, the note will have it's own span on nightly.
    ///
    /// # Span
    ///
    /// The span is ignored on stable, the note effectively inherits its parent's (main message) span
    pub fn span_note(self, span: Span, msg: String) -> Self {
        self.span_range_note(
            SpanRange {
                first: span,
                last: span,
            },
            msg,
        )
    }

    /// Attach a note to your main message
    pub fn note(mut self, msg: String) -> Self {
        self.suggestions.push((SuggestionKind::Note, msg, None));
        self
    }

    /// The message of main warning/error (no notes attached)
    #[must_use]
    pub fn message(&self) -> &str {
        &self.msg
    }

    /// Abort the proc-macro's execution and display the diagnostic.
    ///
    /// # Warnings
    ///
    /// Warnings are not emitted on stable and beta, but this function will abort anyway.
    pub fn abort(self) -> ! {
        self.emit();
        abort_now()
    }

    /// Display the diagnostic while not aborting macro execution.
    ///
    /// # Warnings
    ///
    /// Warnings are ignored on stable/beta
    pub fn emit(self) {
        check_correctness();
        crate::imp::emit_diagnostic(self);
    }
}

/// **NOT PUBLIC API! NOTHING TO SEE HERE!!!**
#[doc(hidden)]
impl Diagnostic {
    pub fn span_suggestion(self, span: Span, suggestion: &str, msg: String) -> Self {
        match suggestion {
            "help" | "hint" => self.span_help(span, msg),
            _ => self.span_note(span, msg),
        }
    }

    pub fn suggestion(self, suggestion: &str, msg: String) -> Self {
        match suggestion {
            "help" | "hint" => self.help(msg),
            _ => self.note(msg),
        }
    }
}

impl ToTokens for Diagnostic {
    fn to_tokens(&self, ts: &mut TokenStream) {
        use std::borrow::Cow;

        fn ensure_lf(buf: &mut String, s: &str) {
            if s.ends_with('\n') {
                buf.push_str(s);
            } else {
                buf.push_str(s);
                buf.push('\n');
            }
        }

        fn diag_to_tokens(
            span_range: SpanRange,
            level: &Level,
            msg: &str,
            suggestions: &[(SuggestionKind, String, Option<SpanRange>)],
        ) -> TokenStream {
            if *level == Level::Warning {
                return TokenStream::new();
            }

            let message = if suggestions.is_empty() {
                Cow::Borrowed(msg)
            } else {
                let mut message = String::new();
                ensure_lf(&mut message, msg);
                message.push('\n');

                for (kind, note, _span) in suggestions {
                    message.push_str("  = ");
                    message.push_str(kind.name());
                    message.push_str(": ");
                    ensure_lf(&mut message, note);
                }
                message.push('\n');

                Cow::Owned(message)
            };

            let mut msg = proc_macro2::Literal::string(&message);
            msg.set_span(span_range.last);
            let group = quote_spanned!(span_range.last=> { #msg } );
            quote_spanned!(span_range.first=> compile_error!#group)
        }

        ts.extend(diag_to_tokens(
            self.span_range,
            &self.level,
            &self.msg,
            &self.suggestions,
        ));
        ts.extend(
            self.children
                .iter()
                .map(|(span_range, msg)| diag_to_tokens(*span_range, &Level::Error, msg, &[])),
        );
    }
}

#[derive(Debug)]
pub(crate) enum SuggestionKind {
    Help,
    Note,
}

impl SuggestionKind {
    fn name(&self) -> &'static str {
        match self {
            SuggestionKind::Note => "note",
            SuggestionKind::Help => "help",
        }
    }
}

#[cfg(feature = "syn2-error")]
impl From<syn2::Error> for Diagnostic {
    fn from(err: syn2::Error) -> Self {
        let tokens = err.to_compile_error();
        from_compile_error(tokens, err.to_string())
    }
}

#[cfg(feature = "syn3-error")]
impl From<syn3::Error> for Diagnostic {
    fn from(err: syn3::Error) -> Self {
        let tokens = err.to_compile_error();
        from_compile_error(tokens, err.to_string())
    }
}

#[cfg(any(feature = "syn2-error", feature = "syn3-error"))]
fn from_compile_error(tokens: TokenStream, fallback_message: String) -> Diagnostic {
    use proc_macro2::{Delimiter, TokenTree};

    fn gut_error(ts: &mut impl Iterator<Item = TokenTree>) -> Option<(SpanRange, String)> {
        let start_span = ts.next()?.span();

        // Skip `:: core : compile_error !`
        for _ in 0..6 {
            ts.next()?;
        }

        let group = match ts.next()? {
            TokenTree::Group(group) => group,
            _ => return None,
        };

        // Currently `syn` builds `compile_error!` invocations
        // exclusively in `ident{"..."}` (braced) form which is not
        // followed by `;` (semicolon).
        //
        // But if it changes to `ident("...");` (parenthesized)
        // or `ident["..."];` (bracketed) form,
        // we will need to skip the `;` as well.
        // Highly unlikely, but better safe than sorry.
        if group.delimiter() == Delimiter::Parenthesis || group.delimiter() == Delimiter::Bracket {
            ts.next()?;
        }

        let lit = match group.stream().into_iter().next()? {
            TokenTree::Literal(lit) => lit,
            _ => return None,
        };

        let last = lit.span();
        let msg = parse_string_literal(&lit.to_string())?;

        Some((
            SpanRange {
                first: start_span,
                last,
            },
            msg,
        ))
    }

    let mut ts = tokens.into_iter();

    let (span_range, msg) = match gut_error(&mut ts) {
        Some(parsed) => parsed,
        None => {
            return Diagnostic::new(Level::Error, fallback_message);
        }
    };

    let mut res = Diagnostic::spanned_range(span_range, Level::Error, msg);

    while let Some((span_range, msg)) = gut_error(&mut ts) {
        res = res.span_range_error(span_range, msg);
    }

    res
}

#[cfg(any(feature = "syn2-error", feature = "syn3-error"))]
fn parse_string_literal(raw: &str) -> Option<String> {
    if let Some(rest) = raw.strip_prefix('r') {
        return parse_raw_string_literal(rest);
    }

    let inner = raw.strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars().peekable();

    while let Some(ch) = chars.next() {
        if ch == '"' {
            return None;
        }
        if ch == '\r' {
            if chars.next() != Some('\n') {
                return None;
            }
            out.push('\n');
            continue;
        }
        if ch != '\\' {
            out.push(ch);
            continue;
        }

        match chars.next()? {
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            't' => out.push('\t'),
            '\\' => out.push('\\'),
            '0' => out.push('\0'),
            '\'' => out.push('\''),
            '"' => out.push('"'),
            'x' => {
                let high = chars.next()?.to_digit(16)?;
                let low = chars.next()?.to_digit(16)?;
                let byte = u8::try_from((high << 4) | low).ok()?;
                if byte > 0x7f {
                    return None;
                }
                out.push(char::from(byte));
            }
            'u' => out.push(parse_unicode_escape(&mut chars)?),
            '\n' => {
                while matches!(chars.peek(), Some(' ' | '\t' | '\n' | '\r')) {
                    chars.next();
                }
            }
            '\r' if chars.peek() == Some(&'\n') => {
                chars.next();
                while matches!(chars.peek(), Some(' ' | '\t' | '\n' | '\r')) {
                    chars.next();
                }
            }
            _ => return None,
        }
    }

    Some(out)
}

#[cfg(any(feature = "syn2-error", feature = "syn3-error"))]
fn parse_raw_string_literal(rest: &str) -> Option<String> {
    let hashes = rest.bytes().take_while(|&b| b == b'#').count();
    let rest = rest.get(hashes..)?;
    let split = rest.len().checked_sub(hashes)?;
    let head = rest.get(..split)?;
    let tail = rest.get(split..)?;
    if !tail.bytes().all(|b| b == b'#') {
        return None;
    }
    let content = head.strip_prefix('"')?.strip_suffix('"')?;
    if !content.contains('\r') {
        return Some(content.to_owned());
    }

    let mut out = String::with_capacity(content.len());
    let mut chars = content.chars();
    while let Some(ch) = chars.next() {
        if ch == '\r' {
            if chars.next() != Some('\n') {
                return None;
            }
            out.push('\n');
        } else {
            out.push(ch);
        }
    }
    Some(out)
}

#[cfg(any(feature = "syn2-error", feature = "syn3-error"))]
fn parse_unicode_escape(chars: &mut impl Iterator<Item = char>) -> Option<char> {
    if chars.next()? != '{' {
        return None;
    }

    let mut value = 0u32;
    let mut digits = 0usize;

    loop {
        match chars.next()? {
            '}' => break,
            '_' if digits > 0 => {}
            ch => {
                let digit = ch.to_digit(16)?;
                digits += 1;
                if digits > 6 {
                    return None;
                }
                value = (value << 4) | digit;
            }
        }
    }

    if digits == 0 {
        return None;
    }

    char::from_u32(value)
}

#[cfg(all(test, any(feature = "syn2-error", feature = "syn3-error")))]
mod tests {
    use super::{from_compile_error, parse_string_literal, Diagnostic, Level};
    use proc_macro2::Span;
    use quote::{quote, ToTokens};

    #[cfg(feature = "syn3-error")]
    #[test]
    fn syn3_error_preserves_escaped_characters() {
        let msg = "expected \"identifier\", found \"literal\"\npath: C:\\dir\\file\t\r\0\x1b";
        let err = syn3::Error::new(Span::call_site(), msg);
        let diag = Diagnostic::from(err);
        let expected = Diagnostic::spanned(Span::call_site(), Level::Error, msg.to_owned());

        assert_eq!(diag.message(), msg);
        assert_eq!(
            diag.to_token_stream().to_string(),
            expected.to_token_stream().to_string()
        );
    }

    #[cfg(feature = "syn3-error")]
    #[test]
    fn syn3_combined_errors_preserve_escaped_children() {
        let mut main = syn3::Error::new(Span::call_site(), "invalid \"outer\" value");
        let child = syn3::Error::new(Span::call_site(), "child \"inner\" note\nsecond line");
        main.combine(child);

        let diag = Diagnostic::from(main);
        assert_eq!(diag.message(), "invalid \"outer\" value");
        assert_eq!(diag.children.len(), 1);
        assert_eq!(diag.children[0].1, "child \"inner\" note\nsecond line");
    }

    #[cfg(feature = "syn2-error")]
    #[test]
    fn syn2_error_preserves_escaped_characters() {
        let msg = "expected \"identifier\", found \"literal\"\npath: C:\\dir\\file";
        let err = syn2::Error::new(Span::call_site(), msg);
        let diag = Diagnostic::from(err);
        let expected = Diagnostic::spanned(Span::call_site(), Level::Error, msg.to_owned());

        assert_eq!(diag.message(), msg);
        assert_eq!(
            diag.to_token_stream().to_string(),
            expected.to_token_stream().to_string()
        );
    }

    #[test]
    fn compile_error_handles_raw_and_malformed_literals() {
        let raw_tokens = quote!(::core::compile_error! { r#"expected "raw" text"# });
        let raw_diag = from_compile_error(raw_tokens, "fallback".to_owned());
        assert_eq!(raw_diag.message(), "expected \"raw\" text");

        let integer_tokens = quote!(::core::compile_error! { 0 });
        let fallback_diag = from_compile_error(integer_tokens, "fallback".to_owned());
        assert_eq!(fallback_diag.message(), "fallback");

        assert_eq!(
            parse_string_literal("\"hello \\u{0041_}\\\n   world\"").as_deref(),
            Some("hello Aworld")
        );
        assert_eq!(parse_string_literal("r#\"incomplete"), None);
        assert_eq!(parse_string_literal("\"\\x80\""), None);
    }
}
