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
        let fallback = err.to_string();
        from_syn_errors(
            err.into_iter()
                .map(|e| (e.to_compile_error(), e.to_string())),
            fallback,
        )
    }
}

#[cfg(feature = "syn3-error")]
impl From<syn3::Error> for Diagnostic {
    fn from(err: syn3::Error) -> Self {
        let fallback = err.to_string();
        from_syn_errors(
            err.into_iter()
                .map(|e| (e.to_compile_error(), e.to_string())),
            fallback,
        )
    }
}

#[cfg(any(feature = "syn2-error", feature = "syn3-error"))]
fn from_syn_errors(
    errors: impl IntoIterator<Item = (TokenStream, String)>,
    fallback_message: String,
) -> Diagnostic {
    // `syn` puts the start span of an error on the first token and the end span on
    // the last one. `syn::Error::span` can't replace them because on stable it
    // returns only the start.
    let mut errors = errors
        .into_iter()
        .map(|(tokens, msg)| (SpanRange::from_tokens(&tokens), msg));

    let Some((span_range, msg)) = errors.next() else {
        return Diagnostic::new(Level::Error, fallback_message);
    };

    errors.fold(
        Diagnostic::spanned_range(span_range, Level::Error, msg),
        |diag, (span_range, msg)| diag.span_range_error(span_range, msg),
    )
}

#[cfg(all(test, any(feature = "syn2-error", feature = "syn3-error")))]
mod tests {
    mod helpers {
        use super::*;

        pub fn byte_ranges(span_range: SpanRange) -> (Range<usize>, Range<usize>) {
            (span_range.first.byte_range(), span_range.last.byte_range())
        }
    }

    use super::{from_syn_errors, Diagnostic, Level, SpanRange};
    use proc_macro2::{Span, TokenStream};
    use quote::{quote_spanned, ToTokens};
    use std::ops::Range;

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
    fn syn_errors_without_items_use_fallback_message_at_call_site() {
        let diag = from_syn_errors(std::iter::empty(), "fallback".to_owned());

        assert_eq!(diag.message(), "fallback");
        assert!(diag.children.is_empty());
        assert_eq!(
            helpers::byte_ranges(diag.span_range),
            helpers::byte_ranges(SpanRange::call_site())
        );
    }

    #[test]
    fn syn_errors_keep_both_ends_of_the_range_for_any_prefix() {
        let source: TokenStream = "macro_name one two three four".parse().unwrap();
        let spans: Vec<Span> = source.into_iter().skip(1).map(|tt| tt.span()).collect();

        let main_end = quote_spanned!(spans[1]=> { "main" });
        let main = quote_spanned!(spans[0]=> compile_error! #main_end);
        let child_end = quote_spanned!(spans[3]=> { "child" });
        let child = quote_spanned!(spans[2]=> ::core::macros::compile_error! #child_end);

        let diag = from_syn_errors(
            [
                (main, "main message".to_owned()),
                (child, "child message".to_owned()),
            ],
            "fallback".to_owned(),
        );

        assert_eq!(diag.message(), "main message");
        assert_eq!(helpers::byte_ranges(diag.span_range), (11..14, 15..18));

        assert_eq!(diag.children.len(), 1);
        let (span_range, msg) = &diag.children[0];
        assert_eq!(msg, "child message");
        assert_eq!(helpers::byte_ranges(*span_range), (19..24, 25..29));
    }
}
