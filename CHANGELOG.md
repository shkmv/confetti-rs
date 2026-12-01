# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.0] - 2026-12-01

### Fixed
- Triple-quoted strings with two quotes in a row inside (`"""x""y"""`) no longer hang the lexer.
- The derive macro now reads plain values: `host "localhost"` gives `localhost`, not `"localhost"`.
  Quoted numbers such as `port "8080"` also work.
- Serialization escapes `"` and `\`, and writes values with line breaks in triple quotes,
  so `to_string` output always parses back to the same values.
- Serialization no longer drops trailing commas or outer quotes from string values.
- `allow_expression_arguments` now reads a balanced `( ... )` as one argument
  (`is_expression` marks that argument). Without the option, `(` is an ordinary character.
- A directive may end at the parent's `}` or at a comment on the same line
  (`layer { size 784 }`, `add 1 # note`).
- A line continuation at the start of a line inside a block is accepted.

### Changed (breaking)
- `Vec<T>` fields are written and read as one argument per item (`tags "a" "b";`) instead of
  one comma-separated string. Items may now contain commas.
- `FromConf::from_str` returns an error if the input has more than one top-level directive.
- Removed options that had no effect: `ConfOptions::{require_semicolons, allow_triple_quotes,
  allow_line_continuations}` and `MapperOptions`.
- Removed the hidden `__private` module; use `ConfArgument::unquoted()` instead of `strip_quotes`.

### Added
- `ConfArgument::unquoted()` returns the plain value of a parsed argument.
- `ValueConverter::from_conf_args` / `to_conf_args` (with default implementations) map a value
  to a directive's whole argument list.

## [0.1.1] - 2025-05-02

### Fixed
- Fixed serialization issues with string and numeric values:
  - Numeric values are now properly serialized without quotes
  - String values with trailing commas now have the commas removed during serialization
  - The `requires_quotes` method now correctly determines when quotes are needed
- Fixed compatibility issues with the `from_file` function:
  - Updated documentation to clarify that two generic parameters are required for the function
  - Added example using `FromConf::from_file()` method directly as an alternative
- Added comprehensive test suite for serialization

## [0.1.0] - 2025-04-18

### Added
- Initial implementation of the Confetti configuration language parser
- Core parser functionality with lexer and AST builder
- Configuration mapping system for conversion between configuration files and Rust structs
- Derive macros for automatic implementation of FromConf and ToConf traits
- Support for various configuration syntax features:
  - Block directives
  - Quoted and triple-quoted strings
  - Line continuations
  - Comments (single-line and multi-line)
- Added comprehensive documentation and examples
- GitHub Actions workflow for continuous integration

### Changed
- Converted original code from C11 to pure Rust implementation
- Enhanced error handling with descriptive error messages
- Improved configuration options for parser customization

### Documentation
- Added detailed README with examples and API documentation
- Included examples for common use cases:
  - Configuration loading and serialization
  - File-based configuration
  - Custom type mapping 