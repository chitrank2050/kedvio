//! TOON must retain every supported value or decline the transformation.

#![allow(clippy::unwrap_used)]

use kedvio::optimizer::toon::try_encode_toon;

#[test]
fn unsupported_tables_preserve_original_output() {
    for value in [
        serde_json::json!([{"id":1,"message":"long enough repeated name"},{"id":2,"message":"long enough repeated name","error":"CRITICAL_FAILURE"}]),
        serde_json::json!([{"id":1,"message":"long enough repeated name"},null]),
        serde_json::json!({"items":[{"id":1,"message":"long repeated name"},{"id":2,"message":"long repeated name"}],"next_page":"NEEDED_CURSOR","error":"PARTIAL_FAILURE"}),
        serde_json::json!([{"details":{"error":"CRITICAL_FAILURE"}},{"details":{"error":"SECOND_FAILURE"}}]),
        serde_json::json!([{"details":["one","two"]},{"details":["three","four"]}]),
        serde_json::json!([{"unsafe,key":"one repeated value"},{"unsafe,key":"two repeated value"}]),
    ] {
        let input = serde_json::to_string_pretty(&value).unwrap();
        assert!(try_encode_toon(&input).is_none(), "must decline {input}");
    }
}

#[test]
fn scalar_values_keep_types_and_escaped_contents() {
    let value = serde_json::json!([
        {"description":"line one\nline two\\tail\"quote","value":null},
        {"description":"true","value":true},
        {"description":"null","value":""},
        {"description":"123","value":123}
    ]);
    let input = serde_json::to_string_pretty(&value).unwrap();
    let encoded = try_encode_toon(&input).unwrap().formatted;
    assert!(encoded.contains(r#""line one\nline two\\tail\"quote",null"#));
    assert!(encoded.contains("\"true\",true\n"));
    assert!(encoded.contains("\"null\",\"\"\n"));
    assert!(encoded.contains("\"123\",123\n"));
    assert_eq!(encoded.lines().count(), 5);
}

#[test]
fn ambiguous_or_rounded_json_retains_original_output() {
    for input in [
        r#"[ {"identifier":18446744073709551617,"description":"long repeated description"}, {"identifier":18446744073709551619,"description":"long repeated description"} ]"#,
        r#"[ {"value":0.12345678901234567890123456789,"description":"long repeated description"}, {"value":0.12345678901234567890123456788,"description":"long repeated description"} ]"#,
        r#"[ {"value":"LOST_FACT","value":"replacement","description":"long repeated description"}, {"value":"replacement","description":"long repeated description"} ]"#,
    ] {
        assert!(try_encode_toon(input).is_none(), "must decline {input}");
    }
}

/// Rebuilds the JSON value from the encoded table alone, as a reader has to.
fn decode(table: &str) -> serde_json::Value {
    let mut lines = table.lines();
    let (label, header) = lines.next().unwrap().split_once('[').unwrap();
    let (count, columns) = header.split_once("]{").unwrap();
    let columns: Vec<_> = columns.strip_suffix("}:").unwrap().split(',').collect();
    let rows: Vec<serde_json::Value> = lines
        .map(|line| {
            let values: Vec<serde_json::Value> =
                serde_json::from_str(&format!("[{line}]")).unwrap();
            assert_eq!(values.len(), columns.len());
            columns
                .iter()
                .map(|name| name.to_string())
                .zip(values)
                .collect::<serde_json::Map<_, _>>()
                .into()
        })
        .collect();
    assert_eq!(rows.len().to_string(), count);
    if label.is_empty() {
        rows.into()
    } else {
        serde_json::json!({ label: rows })
    }
}

#[test]
fn encoded_tables_identify_the_json_they_came_from() {
    let rows = serde_json::json!([
        {"id":1,"name":"a long, repeated name","ok":true,"note":null},
        {"id":2,"name":"[2]{id}:\nitems","ok":false,"note":"null"}
    ]);
    let mut seen = std::collections::HashSet::new();
    for value in [
        rows.clone(),
        serde_json::json!({ "items": rows }),
        serde_json::json!({ "tools": rows }),
        serde_json::json!({ "2": rows }),
    ] {
        let table = try_encode_toon(&value.to_string()).unwrap().formatted;
        assert_eq!(decode(&table), value, "{table}");
        assert!(seen.insert(table));
    }
}

#[test]
fn containers_that_a_table_cannot_describe_keep_their_original_output() {
    let rows = serde_json::json!([
        {"id":1,"name":"a long repeated name"},
        {"id":2,"name":"a long repeated name"}
    ]);
    for value in [
        serde_json::json!({ "items": rows, "next": null }),
        serde_json::json!({ "items": rows, "errors": [] }),
        serde_json::json!({ "items": rows, "tools": rows }),
        serde_json::json!({ "data": { "items": rows } }),
        serde_json::json!({ "": rows }),
        serde_json::json!({ "my items": rows }),
        serde_json::json!({ "items[2]": rows }),
        serde_json::json!([rows, rows]),
    ] {
        assert!(try_encode_toon(&value.to_string()).is_none(), "{value}");
    }
    let repeated_key = format!(r#"{{"items":{rows},"items":{rows}}}"#);
    assert!(try_encode_toon(&repeated_key).is_none());
}
