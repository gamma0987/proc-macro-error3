# proc-macro-error3 Knowledge Base

## Overview

Maintained fork of `proc-macro-error`: panic-like error reporting for proc-macro
authors. The main crate provides the macros and diagnostics; the attribute crate
generates code that calls back into it.

## Structure

```text
src/                    # proc-macro-error3, the main crate
src/imp/                # one backend per toolchain, picked by the `nightly` feature
proc-macro-error-attr/  # published as proc-macro-error-attr3
test-crate/             # unpublished proc-macros that the UI tests call
tests/ui/               # trybuild compile-fail cases with .stderr fixtures
tests/ui-pass/          # trybuild cases that must compile
```

## Where To Look

| Task                                | Location                                | Notes                                                   |
| ----------------------------------- | --------------------------------------- | ------------------------------------------------------- |
| Add a UI test                       | `test-crate/lib.rs`, `tests/ui/`        | Macro, `<name>.rs` calling it, then generated `.stderr` |
| Add a `#[proc_macro_error]` setting | `proc-macro-error-attr/src/settings.rs` | `tests/ui/unknown_setting.stderr` lists the settings    |
| Change `syn::Error` conversion      | `src/diagnostic.rs`                     | Takes the range from the tokens of `to_compile_error`   |

## Code Map

| Symbol              | Type     | Location            | Role                                                     |
| ------------------- | -------- | ------------------- | -------------------------------------------------------- |
| `entry_point`       | function | `src/lib.rs`        | Wraps each macro, catches aborts, emits collected errors |
| `check_correctness` | function | `src/lib.rs`        | Panics when the API is used outside `entry_point`        |
| `__export`          | module   | `src/lib.rs`        | Support code for the exported macros                     |
| `Diagnostic`        | struct   | `src/diagnostic.rs` | A single error or warning with its notes and help        |
| `from_syn_errors`   | function | `src/diagnostic.rs` | Combines `syn::Error` items into one `Diagnostic`        |

## Conventions

- Use the `just` recipes, not bare `cargo`: they set the toolchains and
  features.
- Preserve the original `proc-macro-error` API if possible.
- `src/imp/fallback.rs` (stable) and `src/imp/delegate.rs` (nightly) expose the
  same functions. Change them together. Stable drops warnings.
- Exported macros refer to crate items through `$crate::` paths.
- `from_syn_errors` uses only the first and last token spans of syn's
  `to_compile_error`, never its token layout, and never panics.
- Settings shared by the crates live in the `[workspace.*]` tables of the root
  `Cargo.toml`.
- Add new development-only files in the root to `exclude` in `Cargo.toml`, or
  they ship in the published crate.
- The feature and limitation texts exist in both `README.md` and the crate docs
  in `src/lib.rs`. Change both.
- Record user-visible changes of either crate under `# Unreleased` in
  `CHANGELOG.md`.
- Raise the MSRV only in a minor release, never in a patch. Update `Cargo.toml`,
  `Justfile`, `.github/workflows/ci.yml` and `README.md` together.

## Anti-Patterns

- Do not edit `.stderr` fixtures by hand. Run `just test-ui-overwrite` with an
  up-to-date stable toolchain and review the diff.
- Do not rename or remove `entry_point` or `__export`. They are hidden from the
  docs, but generated code and exported macros call them.
- Do not shorten the `FIRST_ARG_MUST_EITHER_BE_...` method name. Users read it
  in compiler errors.
- Do not add `syn` to `proc-macro-error-attr`. Its parser is written by hand.
- Do not use TOML 1.1 syntax such as multi-line inline tables. The MSRV cargo
  cannot parse it.
- Do not edit version numbers by hand. bump-my-version updates them through
  `.bumpversion/version.toml`.

## Commands

```bash
just fmt-all            # format Rust, TOML, Markdown, JSON and YAML
just check-fmt-all      # check formatting and spelling
just lint               # clippy on stable and nightly, warnings are errors
just lint-msrv          # check the library with the MSRV toolchain
just test               # all tests except the UI tests
just test-ui            # UI tests on stable
just test-ui-overwrite  # regenerate the .stderr fixtures
just test-features      # syn feature combinations
just test-doc           # doc tests on stable and nightly
just test-all           # everything above that tests
```

## Notes

- CI does not run `just test-features` or `just test-doc`. Run them after
  changing features or docs.
