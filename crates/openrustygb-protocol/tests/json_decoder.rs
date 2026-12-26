//! Decoder limits and nlohmann compatibility, through the public API.

use openrustygb_protocol::{
    Json, JsonError, decode_profile, decode_settings, encode_profile, encode_settings,
};

fn text(value: &str) -> Json {
    Json::String(value.to_string())
}

fn nested_arrays(depth: usize) -> String {
    "[".repeat(depth) + &"]".repeat(depth)
}

fn nested_objects(depth: usize) -> String {
    r#"{"k":"#.repeat(depth) + "0" + &"}".repeat(depth)
}

#[test]
fn nesting_is_accepted_to_the_limit_and_refused_past_it() {
    for build in [nested_arrays, nested_objects] {
        let value = decode_settings(build(128).as_bytes()).unwrap();
        let encoded = encode_settings(&value);
        assert_eq!(decode_settings(encoded.as_bytes()), Ok(value));
        assert_eq!(
            decode_settings(build(129).as_bytes()),
            Err(JsonError::Depth)
        );
    }
}

#[test]
fn hostile_nesting_is_an_error_instead_of_a_stack_overflow() {
    for unit in ["[", r#"{"k":"#, r#"[{"k":"#] {
        let hostile = unit.repeat(200_000);
        assert_eq!(decode_settings(hostile.as_bytes()), Err(JsonError::Depth));
        assert_eq!(decode_profile(hostile.as_bytes()), Err(JsonError::Depth));
    }
}

#[test]
fn siblings_do_not_count_as_nesting() {
    let wide = format!("[{}[]]", "[{}],".repeat(1_000));
    let Ok(Json::Array(items)) = decode_settings(wide.as_bytes()) else {
        panic!("wide array was refused");
    };
    assert_eq!(items.len(), 1_001);
}

#[test]
fn utf8_text_round_trips_unchanged() {
    let source = "{\n    \"clé\": \"Größe 键盘 😀\"\n}";
    let value = decode_settings(source.as_bytes()).unwrap();
    assert_eq!(value.object_get("clé"), Some(&text("Größe 键盘 😀")));
    assert_eq!(encode_settings(&value), source);
    assert_eq!(encode_profile(&value), format!("{source}\n"));
}

#[test]
fn ill_formed_utf8_is_refused() {
    for bytes in [
        b"\"\xff\"".as_slice(),
        b"\"\xc3\"",
        b"\"\xc0\xaf\"",
        b"\"\xed\xa0\x80\"",
        b"\"\xf4\x90\x80\x80\"",
        b"\"\xe2\x82",
    ] {
        assert_eq!(decode_settings(bytes), Err(JsonError::Encoding));
    }
}

#[test]
fn one_leading_byte_order_mark_is_skipped() {
    assert_eq!(decode_settings(b"\xef\xbb\xbf 1"), Ok(Json::Int(1)));
    assert_eq!(
        decode_settings(b"\xef\xbb\xbf\xef\xbb\xbf1"),
        Err(JsonError::Syntax)
    );
    assert_eq!(decode_settings(b"1\xef\xbb\xbf"), Err(JsonError::Syntax));
}

#[test]
fn surrogate_pairs_join_and_lone_halves_are_refused() {
    assert_eq!(
        decode_settings(br#""a\uD83D\uDE00b\u00e9\udbff\udfff""#),
        Ok(text("a😀bé\u{10ffff}"))
    );
    for source in [
        r#""\ud83d""#,
        r#""\ud83dx""#,
        r#""\ud83d\n""#,
        r#""\ud83d\u0041""#,
        r#""\ud83d\ud83d""#,
        r#""\ude00""#,
        r#""\u12g4""#,
        r#""\x41""#,
    ] {
        assert_eq!(
            decode_settings(source.as_bytes()),
            Err(JsonError::Escape),
            "{source}"
        );
    }
}

#[test]
fn a_repeated_key_keeps_its_first_position_and_last_value() {
    let source = br#"{"api_version":1,"name":"x","api_\u0076ersion":[5],"api_version":7}"#;
    let expected = Json::Object(vec![
        ("api_version".to_string(), Json::Int(7)),
        ("name".to_string(), text("x")),
    ]);
    let value = decode_settings(source).unwrap();
    assert_eq!(value.object_get("api_version"), Some(&Json::Int(7)));
    assert_eq!(value, expected);

    let separate = decode_settings(br#"[{"a":1},{"a":2,"A":3}]"#).unwrap();
    assert_eq!(
        separate,
        Json::Array(vec![
            Json::Object(vec![("a".to_string(), Json::Int(1))]),
            Json::Object(vec![
                ("a".to_string(), Json::Int(2)),
                ("A".to_string(), Json::Int(3)),
            ]),
        ])
    );
}

#[test]
fn integers_cover_the_whole_i64_range() {
    for (source, expected) in [
        ("0", 0),
        ("-0", 0),
        ("10", 10),
        ("9223372036854775807", i64::MAX),
        ("-9223372036854775808", i64::MIN),
    ] {
        assert_eq!(
            decode_settings(source.as_bytes()),
            Ok(Json::Int(expected)),
            "{source}"
        );
    }
    for source in [
        "-",
        "01",
        "00",
        "-01",
        "9223372036854775808",
        "-9223372036854775809",
    ] {
        assert_eq!(
            decode_settings(source.as_bytes()),
            Err(JsonError::Number),
            "{source}"
        );
    }
}

#[test]
fn fractions_and_exponents_keep_their_spelling_and_are_not_integers() {
    for source in [
        "0.5",
        "-0.0",
        "1.0",
        "1.50",
        "1e3",
        "1E+03",
        "-12.5e-7",
        "0e999",
        "1e-999",
        "0.1000000000000000055511151231257827",
        "1.7976931348623157e308",
        "9223372036854775808.0",
    ] {
        let value = decode_settings(source.as_bytes()).unwrap();
        let Json::Float(number) = &value else {
            panic!("{source} decoded as {value:?}");
        };
        assert_eq!(number.as_str(), source);
        assert_eq!(value.as_int(), None, "{source}");
        assert_eq!(value.as_str(), None, "{source}");
        assert_eq!(encode_settings(&value), source);
    }
}

#[test]
fn unknown_fractional_metadata_round_trips_beside_typed_integers() {
    let source = r#"{
    "profile_version": 6,
    "third_party": {
        "gamma": 2.20,
        "curve": [
            0.0,
            1,
            -2.5E-3
        ]
    }
}"#;
    let settings = decode_settings(source.as_bytes()).unwrap();
    assert_eq!(settings.object_get("profile_version"), Some(&Json::Int(6)));
    assert_eq!(encode_settings(&settings), source);

    let file = format!("{source}\n");
    let profile = decode_profile(file.as_bytes()).unwrap();
    assert_eq!(profile, settings);
    assert_eq!(encode_profile(&profile), file);
}

#[test]
fn a_whole_valued_fraction_does_not_pass_as_an_integer_field() {
    // The plugin host reads `api_version` this way.
    for source in [
        r#"{"api_version":1.0}"#,
        r#"{"api_version":1e0}"#,
        r#"{"api_version":1,"api_version":1.0}"#,
    ] {
        let value = decode_settings(source.as_bytes()).unwrap();
        let field = value.object_get("api_version").unwrap();
        assert_eq!(field.as_int(), None, "{source}");
    }
}

#[test]
fn malformed_and_overflowing_fractions_are_refused() {
    for source in [
        "1.",
        "-1.",
        "1.e3",
        "-.5",
        "1e",
        "1E",
        "1e+",
        "1e-",
        "1.5e",
        "1.x",
        "1ex",
        "01.5",
        "00e1",
        "-01e1",
        "-inf",
        "1e309",
        "-1e309",
        "1e99999999999999999999",
    ] {
        assert_eq!(
            decode_settings(source.as_bytes()),
            Err(JsonError::Number),
            "{source}"
        );
    }
    for source in [
        ".5", "+1.5", "1.5.5", "1e3.5", "1e3e3", "1.5f", "1_0.5", "0x1.8p1", "NaN", "Infinity",
    ] {
        assert_eq!(
            decode_settings(source.as_bytes()),
            Err(JsonError::Syntax),
            "{source}"
        );
    }
}

#[test]
fn a_very_long_fraction_keeps_every_digit() {
    let source = format!("0.{}e-7", "123456789".repeat(100_000));
    let value = decode_settings(source.as_bytes()).unwrap();
    assert_eq!(encode_settings(&value), source);
}

#[test]
fn text_outside_the_grammar_is_refused() {
    for source in [
        "[1,]",
        r#"{"a":1,}"#,
        "{a:1}",
        r#"{"a" 1}"#,
        "[1 2]",
        "+1",
        "nulL",
        "1 1",
        "[] x",
        "\u{c}1",
        "\u{a0}1",
        "\"a\nb\"",
        "/**/1",
    ] {
        assert_eq!(
            decode_settings(source.as_bytes()),
            Err(JsonError::Syntax),
            "{source:?}"
        );
    }
    for source in [
        "",
        " ",
        "{",
        "[",
        "[1",
        "[1,",
        r#"{"a""#,
        r#"{"a":"#,
        r#"{"a":1,"#,
        "\"a",
        "\"\\",
        "\"\\ud83d",
        "tru",
    ] {
        assert_eq!(
            decode_settings(source.as_bytes()),
            Err(JsonError::Truncated),
            "{source:?}"
        );
    }
}
