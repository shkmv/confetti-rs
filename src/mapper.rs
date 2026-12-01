use std::error::Error;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::lexer::is_line_terminator;
use crate::{parse, ConfArgument, ConfDirective, ConfOptions};

/// Error type for mapping operations
#[derive(Debug)]
pub enum MapperError {
    /// Error during parsing
    ParseError(String),
    /// Error during serialization
    SerializeError(String),
    /// Error during file I/O
    IoError(io::Error),
    /// Error during value conversion
    ConversionError(String),
    /// Error when a required field is missing
    MissingField(String),
}

impl Error for MapperError {}

impl fmt::Display for MapperError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MapperError::ParseError(msg) => write!(f, "Parse error: {}", msg),
            MapperError::SerializeError(msg) => write!(f, "Serialization error: {}", msg),
            MapperError::IoError(err) => write!(f, "I/O error: {}", err),
            MapperError::ConversionError(msg) => write!(f, "Conversion error: {}", msg),
            MapperError::MissingField(name) => write!(f, "Missing required field: {}", name),
        }
    }
}

impl From<io::Error> for MapperError {
    fn from(error: io::Error) -> Self {
        MapperError::IoError(error)
    }
}

impl From<crate::ConfError> for MapperError {
    fn from(error: crate::ConfError) -> Self {
        MapperError::ParseError(error.to_string())
    }
}

/// Trait for types that can be mapped from configuration
pub trait FromConf: Sized {
    /// Convert from a configuration directive to the implementing type
    fn from_directive(directive: &ConfDirective) -> Result<Self, MapperError>;

    /// Create an instance from a configuration string with exactly one top-level directive
    fn from_str(s: &str) -> Result<Self, MapperError> {
        let conf_unit = parse(s, ConfOptions::default())?;
        match conf_unit.directives.as_slice() {
            [directive] => Self::from_directive(directive),
            [] => Err(MapperError::ParseError("No directives found".into())),
            more => Err(MapperError::ParseError(format!(
                "Expected one top-level directive, found {}",
                more.len()
            ))),
        }
    }

    /// Create an instance from a file
    fn from_file<P: AsRef<Path>>(path: P) -> Result<Self, MapperError> {
        let content = fs::read_to_string(path)?;
        Self::from_str(&content)
    }
}

/// Trait for types that can be mapped to configuration
pub trait ToConf {
    /// Convert the implementing type to a configuration directive
    fn to_directive(&self) -> Result<ConfDirective, MapperError>;

    /// Convert the implementing type to a configuration string
    fn to_string(&self) -> Result<String, MapperError> {
        let directive = self.to_directive()?;
        let mut result = String::new();
        serialize_directive(&directive, &mut result, 0);
        Ok(result)
    }

    /// Write the implementing type to a file
    fn to_file<P: AsRef<Path>>(&self, path: P) -> Result<(), MapperError> {
        let content = self.to_string()?;
        fs::write(path, content)?;
        Ok(())
    }
}

// Writes a directive built by `ToConf`: quoted argument values are plain text.
fn serialize_directive(directive: &ConfDirective, output: &mut String, depth: usize) {
    let indent = "  ".repeat(depth);
    output.push_str(&indent);
    output.push_str(&directive.name.value);

    for arg in &directive.arguments {
        output.push(' ');
        if arg.is_quoted {
            push_quoted(output, &arg.value);
        } else {
            output.push_str(&arg.value);
        }
    }

    if directive.children.is_empty() {
        output.push_str(";\n");
    } else {
        output.push_str(" {\n");
        for child in &directive.children {
            serialize_directive(child, output, depth + 1);
        }
        output.push_str(&indent);
        output.push_str("}\n");
    }
}

// Quotes and escapes a value so that `ConfArgument::unquoted` gives it back.
fn push_quoted(output: &mut String, value: &str) {
    // Line breaks are only allowed inside triple quotes.
    let quote = if value.contains(is_line_terminator) {
        "\"\"\""
    } else {
        "\""
    };
    output.push_str(quote);
    for c in value.chars() {
        if c == '\\' || c == '"' {
            output.push('\\');
        }
        output.push(c);
    }
    output.push_str(quote);
}

/// Value converter trait for converting between config strings and Rust types
pub trait ValueConverter: Sized {
    /// Convert from a plain (unquoted, unescaped) string to this type
    fn from_conf_value(value: &str) -> Result<Self, MapperError>;

    /// Convert this type to a plain string representation
    fn to_conf_value(&self) -> Result<String, MapperError>;

    /// Determine if this type requires quotes when serialized
    fn requires_quotes(&self) -> bool {
        true // By default all types require quotes, except for those that override this method
    }

    /// Read the value from a directive's parsed arguments. Default: the first argument.
    fn from_conf_args(args: &[ConfArgument]) -> Result<Self, MapperError> {
        match args.first() {
            Some(arg) => Self::from_conf_value(&arg.unquoted()),
            None => Err(MapperError::ConversionError(
                "Expected a value, found none".into(),
            )),
        }
    }

    /// Write the value as a directive's arguments. Default: one argument.
    fn to_conf_args(&self) -> Result<Vec<ConfArgument>, MapperError> {
        Ok(vec![ConfArgument {
            value: self.to_conf_value()?,
            span: 0..0,
            is_quoted: self.requires_quotes(),
            is_triple_quoted: false,
            is_expression: false,
        }])
    }
}

impl ValueConverter for String {
    fn from_conf_value(value: &str) -> Result<Self, MapperError> {
        Ok(value.to_string())
    }

    fn to_conf_value(&self) -> Result<String, MapperError> {
        Ok(self.clone())
    }
}

impl ValueConverter for bool {
    fn from_conf_value(value: &str) -> Result<Self, MapperError> {
        match value.to_lowercase().as_str() {
            "true" | "yes" | "on" | "1" => Ok(true),
            "false" | "no" | "off" | "0" => Ok(false),
            _ => Err(MapperError::ConversionError(format!(
                "Cannot convert '{}' to bool",
                value
            ))),
        }
    }

    fn to_conf_value(&self) -> Result<String, MapperError> {
        Ok(self.to_string())
    }

    fn requires_quotes(&self) -> bool {
        false
    }
}

macro_rules! impl_number {
    ($($t:ty),*) => {$(
        impl ValueConverter for $t {
            fn from_conf_value(value: &str) -> Result<Self, MapperError> {
                value.parse::<$t>().map_err(|e| {
                    MapperError::ConversionError(format!(
                        "Cannot convert '{}' to {}: {}",
                        value,
                        stringify!($t),
                        e
                    ))
                })
            }

            fn to_conf_value(&self) -> Result<String, MapperError> {
                Ok(self.to_string())
            }

            fn requires_quotes(&self) -> bool {
                false
            }
        }
    )*};
}

impl_number!(i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize, f32, f64);

impl ValueConverter for char {
    fn from_conf_value(value: &str) -> Result<Self, MapperError> {
        let mut chars = value.chars();
        match (chars.next(), chars.next()) {
            (Some(c), None) => Ok(c),
            _ => Err(MapperError::ConversionError(format!(
                "Cannot convert '{}' to char: expected single character",
                value
            ))),
        }
    }

    fn to_conf_value(&self) -> Result<String, MapperError> {
        Ok(self.to_string())
    }

    fn requires_quotes(&self) -> bool {
        true
    }
}

impl ValueConverter for PathBuf {
    fn from_conf_value(value: &str) -> Result<Self, MapperError> {
        Ok(PathBuf::from(value))
    }

    fn to_conf_value(&self) -> Result<String, MapperError> {
        self.to_str()
            .map(|s| s.to_string())
            .ok_or_else(|| MapperError::ConversionError("Path contains invalid UTF-8".to_string()))
    }

    fn requires_quotes(&self) -> bool {
        true
    }
}

impl<T: ValueConverter> ValueConverter for Option<T> {
    fn from_conf_value(value: &str) -> Result<Self, MapperError> {
        if value.trim().is_empty() {
            Ok(None)
        } else {
            Ok(Some(T::from_conf_value(value)?))
        }
    }

    fn to_conf_value(&self) -> Result<String, MapperError> {
        match self {
            Some(val) => val.to_conf_value(),
            None => Ok("".to_string()),
        }
    }

    fn requires_quotes(&self) -> bool {
        match self {
            Some(val) => val.requires_quotes(),
            None => false,
        }
    }

    fn from_conf_args(args: &[ConfArgument]) -> Result<Self, MapperError> {
        if args.is_empty() {
            Ok(None)
        } else {
            Ok(Some(T::from_conf_args(args)?))
        }
    }

    fn to_conf_args(&self) -> Result<Vec<ConfArgument>, MapperError> {
        match self {
            Some(val) => val.to_conf_args(),
            None => Ok(vec![]),
        }
    }
}

/// A list is written as one argument per item: `tags "a" "b";`.
impl<T: ValueConverter> ValueConverter for Vec<T> {
    /// A single value is a list with one item.
    fn from_conf_value(value: &str) -> Result<Self, MapperError> {
        Ok(vec![T::from_conf_value(value)?])
    }

    /// Only a one-item list fits in one string; use `to_conf_args` for the rest.
    fn to_conf_value(&self) -> Result<String, MapperError> {
        match self.as_slice() {
            [one] => one.to_conf_value(),
            _ => Err(MapperError::SerializeError(format!(
                "A list with {} items cannot be one value; use to_conf_args",
                self.len()
            ))),
        }
    }

    fn requires_quotes(&self) -> bool {
        self.first().is_none_or(T::requires_quotes)
    }

    fn from_conf_args(args: &[ConfArgument]) -> Result<Self, MapperError> {
        args.iter()
            .map(|arg| T::from_conf_value(&arg.unquoted()))
            .collect()
    }

    fn to_conf_args(&self) -> Result<Vec<ConfArgument>, MapperError> {
        let mut args = Vec::with_capacity(self.len());
        for item in self {
            args.extend(item.to_conf_args()?);
        }
        Ok(args)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arg(value: &str, is_quoted: bool) -> ConfArgument {
        ConfArgument {
            value: value.to_string(),
            span: 0..0,
            is_quoted,
            is_triple_quoted: false,
            is_expression: false,
        }
    }

    fn directive(name: &str, arguments: Vec<ConfArgument>) -> ConfDirective {
        ConfDirective {
            name: arg(name, false),
            arguments,
            children: vec![],
        }
    }

    #[test]
    fn test_server_config_serialization() {
        let mut root = directive("ServerConfig", vec![]);
        root.children = vec![
            directive("host", vec![arg("127.0.0.1", true)]),
            directive("port", vec![arg("3000", false)]),
        ];
        let mut output = String::new();
        serialize_directive(&root, &mut output, 0);
        assert_eq!(
            output,
            "ServerConfig {\n  host \"127.0.0.1\";\n  port 3000;\n}\n"
        );
    }

    #[test]
    fn test_quoted_values_round_trip() {
        let values = [
            "a\"b",
            "x,",
            "\"quoted\"",
            "back\\slash",
            "two\nlines",
            "ends with quote\"",
            "",
        ];
        for value in values {
            let mut output = String::new();
            serialize_directive(&directive("k", vec![arg(value, true)]), &mut output, 0);
            let unit = parse(&output, ConfOptions::default())
                .unwrap_or_else(|e| panic!("{:?} -> {:?}: {}", value, output, e));
            assert_eq!(
                unit.directives[0].arguments[0].unquoted(),
                value,
                "{:?}",
                output
            );
        }
    }

    #[test]
    fn test_vec_round_trip_as_arguments() {
        let list = vec!["a, b".to_string(), "c".to_string()];
        let mut output = String::new();
        serialize_directive(
            &directive("tags", list.to_conf_args().unwrap()),
            &mut output,
            0,
        );
        assert_eq!(output, "tags \"a, b\" \"c\";\n");
        let unit = parse(&output, ConfOptions::default()).unwrap();
        let back = Vec::<String>::from_conf_args(&unit.directives[0].arguments).unwrap();
        assert_eq!(back, list);

        let empty: Vec<i32> = vec![];
        assert!(empty.to_conf_args().unwrap().is_empty());
        assert_eq!(Vec::<i32>::from_conf_args(&[]).unwrap(), empty);
    }

    #[test]
    fn test_numbers_from_quoted_arguments() {
        let unit = parse("port \"8080\" 1.5", ConfOptions::default()).unwrap();
        let args = &unit.directives[0].arguments;
        assert_eq!(u16::from_conf_args(args).unwrap(), 8080);
        assert_eq!(f64::from_conf_value(&args[1].unquoted()).unwrap(), 1.5);
        assert!(i8::from_conf_value("300").is_err());
    }

    #[test]
    fn test_from_str_rejects_extra_directives() {
        struct Any;
        impl FromConf for Any {
            fn from_directive(_: &ConfDirective) -> Result<Self, MapperError> {
                Ok(Any)
            }
        }
        assert!(Any::from_str("a 1").is_ok());
        assert!(Any::from_str("").is_err());
        assert!(Any::from_str("a 1\nb 2").is_err());
    }

    #[test]
    fn test_requires_quotes() {
        assert!(String::from("test").requires_quotes());
        assert!(!3000.requires_quotes());
        assert!(!std::f64::consts::PI.requires_quotes());
        assert!(!true.requires_quotes());
    }
}
