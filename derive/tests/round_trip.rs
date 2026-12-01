use confetti_derive::ConfMap;
use confetti_rs::{from_str, to_string, MapperError};

#[derive(ConfMap, Debug, PartialEq)]
struct Server {
    host: String,
    port: u16,
    tags: Vec<String>,
    #[conf_map(name = "log-level")]
    log_level: Option<String>,
}

#[test]
fn reads_plain_strings_and_lists() {
    let s: Server =
        from_str("Server {\n host \"localhost\";\n port 80;\n tags \"a, b\" c;\n}").unwrap();
    assert_eq!(s.host, "localhost");
    assert_eq!(s.port, 80);
    assert_eq!(s.tags, vec!["a, b", "c"]);
    assert_eq!(s.log_level, None);
}

#[test]
fn round_trips_tricky_values() {
    let s = Server {
        host: "a\"b\\c,".into(),
        port: 1,
        tags: vec![],
        log_level: Some("two\nlines".into()),
    };
    let text = to_string(&s).unwrap();
    assert_eq!(from_str::<Server>(&text).unwrap(), s, "{}", text);
}

#[test]
fn missing_required_field_is_an_error() {
    let err = from_str::<Server>("Server {\n port 80;\n tags;\n}").unwrap_err();
    assert!(matches!(err, MapperError::MissingField(ref f) if f == "host"));
}
