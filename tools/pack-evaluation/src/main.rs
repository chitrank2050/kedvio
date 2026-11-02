//! Isolated, synthetic-input probes. This binary is not part of the Kedvio CLI.
#![forbid(unsafe_code)]

use kedvio::commands::outline;
#[cfg(feature = "codec-toon")]
use kedvio::commands::pack;
use serde_json::{Value, json};
use std::{error::Error, fs};
#[cfg(feature = "syntax-syn")]
mod followup;

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args().collect();
    let mode = args.get(1).ok_or("expected source or data")?;
    let path = args.get(2).ok_or("expected fixture path")?;
    let source = fs::read_to_string(path)?;
    let result = match mode.as_str() {
        "source" => {
            let mut result = source_probe(path, &source)?;
            let mut elapsed = Vec::new();
            for iteration in 0..35 {
                let start = std::time::Instant::now();
                std::hint::black_box(source_probe(path, &source)?);
                if iteration >= 5 {
                    elapsed.push(start.elapsed().as_nanos() as u64);
                }
            }
            result["latency_ns"] = json!(elapsed);
            result
        }
        "data" => data_probe(&source)?,
        #[cfg(feature = "syntax-syn")]
        "nested-source" => followup::extract(&source),
        _ => return Err("unknown probe".into()),
    };
    println!("{}", serde_json::to_string(&result)?);
    Ok(())
}

fn source_probe(path: &str, source: &str) -> Result<Value, Box<dyn Error>> {
    let engine = std::env::var("EVALUATION_ENGINE").unwrap_or_else(|_| "lexical".into());
    match engine.as_str() {
        "lexical" => {
            let result = outline::extract_outline(path, source);
            Ok(
                json!({"status":"parsed", "spans":result.symbols.iter().map(|s| [s.start_line,s.end_line]).collect::<Vec<_>>() }),
            )
        }
        #[cfg(feature = "syntax-syn")]
        "syn" => {
            use syn::spanned::Spanned;
            match syn::parse_file(source) {
                Ok(file) => Ok(
                    json!({"status":"parsed", "spans":file.items.iter().map(|item| [item.span().start().line,item.span().end().line]).collect::<Vec<_>>() }),
                ),
                Err(_) => Ok(json!({"status":"fallback", "spans":[]})),
            }
        }
        #[cfg(feature = "syntax-tree-sitter")]
        "tree-sitter" => {
            let mut parser = tree_sitter::Parser::new();
            parser.set_language(&tree_sitter_rust::LANGUAGE.into())?;
            let tree = parser.parse(source, None).ok_or("parser cancelled")?;
            let root = tree.root_node();
            if root.has_error() {
                return Ok(json!({"status":"fallback", "spans":[]}));
            }
            let mut cursor = root.walk();
            let spans: Vec<_> = root
                .named_children(&mut cursor)
                .filter(|n| {
                    !matches!(
                        n.kind(),
                        "line_comment"
                            | "block_comment"
                            | "attribute_item"
                            | "inner_attribute_item"
                    )
                })
                .map(|n| [n.start_position().row + 1, n.end_position().row + 1])
                .collect();
            Ok(json!({"status":"parsed", "spans":spans}))
        }
        _ => Err("engine not compiled into probe".into()),
    }
}

fn data_probe(source: &str) -> Result<Value, Box<dyn Error>> {
    let parsed: Value = serde_json::from_str(source)?;
    let hook = kedvio::optimizer::toon::try_encode_toon(source).map(|v| v.formatted);
    #[allow(unused_mut)]
    let mut result = json!({"hook":hook,"minified":serde_json::to_string(&parsed)?});
    #[cfg(feature = "codec-toon")]
    {
        let encoded = toon_format::encode_default(&parsed)?;
        let decoded = toon_format::decode_strict::<Value>(&encoded);
        let decoded = match decoded {
            Ok(value) => json!({"status":"decoded", "value":value}),
            Err(_) => json!({"status":"error"}),
        };
        // Explicit format/instruction cost, identical source path in each control.
        let instruction =
            "Data format: TOON. Decode the root value preserving JSON types and array order.\n";
        let content = format!("{instruction}{encoded}");
        let mut documents = serde_json::Map::new();
        for (name, format) in [
            ("xml", pack::PackFormat::Xml),
            ("markdown", pack::PackFormat::Markdown),
            ("json", pack::PackFormat::Json),
        ] {
            let render = |value: String| {
                pack::serialize_bundle(
                    &[pack::PackedFile {
                        rel_path: "fixture.json".into(),
                        mode: pack::FileMode::Full,
                        content: value,
                    }],
                    format,
                )
            };
            documents.insert(name.into(),json!({"original":render(source.into())?,"minified":render(serde_json::to_string(&parsed)?)?,"toon":label_toon(render(content.clone())?,format)?}));
        }
        result["encoded"] = encoded.into();
        result["decoded"] = decoded;
        result["documents"] = documents.into();
    }
    Ok(result)
}

#[cfg(feature = "codec-toon")]
fn label_toon(document: String, format: pack::PackFormat) -> Result<String, Box<dyn Error>> {
    Ok(match format {
        pack::PackFormat::Xml => document.replacen(
            " mode=\"full\">",
            " mode=\"full\" content-format=\"toon/4.4\">",
            1,
        ),
        pack::PackFormat::Markdown => document
            .replacen("(mode: full)", "(mode: full; content-format: toon/4.4)", 1)
            .replacen("```json\n", "```toon\n", 1),
        pack::PackFormat::Json => {
            let mut records: Value = serde_json::from_str(&document)?;
            records[0]["content_format"] = "toon/4.4".into();
            serde_json::to_string_pretty(&records)? + "\n"
        }
    })
}
