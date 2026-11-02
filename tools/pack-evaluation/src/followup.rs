//! Research-only nested Rust signature extraction; no production integration.
use serde_json::{Value, json};

#[cfg(feature = "syntax-syn")]
pub(crate) fn extract(source: &str) -> Value {
    match syn::parse_file(source) {
        Ok(file) => {
            let mut declarations = Vec::new();
            items(source, &file.items, "", &mut declarations);
            json!({"status":"parsed", "declarations":declarations})
        }
        Err(_) => json!({"status":"fallback", "content":source}),
    }
}

#[cfg(feature = "syntax-syn")]
fn text(source: &str, start: proc_macro2::LineColumn, end: proc_macro2::LineColumn) -> String {
    fn offset(source: &str, point: proc_macro2::LineColumn) -> Option<usize> {
        let mut lines = source.split_inclusive('\n');
        let before: usize = lines
            .by_ref()
            .take(point.line.saturating_sub(1))
            .map(str::len)
            .sum();
        let line = lines.next().unwrap_or("");
        line.char_indices()
            .map(|(byte, _)| byte)
            .chain(std::iter::once(line.len()))
            .nth(point.column)
            .map(|byte| before + byte)
    }
    offset(source, start)
        .zip(offset(source, end))
        .and_then(|(start, end)| source.get(start..end))
        .unwrap_or("")
        .to_owned()
}

#[cfg(feature = "syntax-syn")]
fn declaration(
    source: &str,
    span: proc_macro2::Span,
    signature: &syn::Signature,
    body: Option<proc_macro2::Span>,
    scope: &str,
) -> Value {
    use syn::spanned::Spanned;
    json!({"name":format!("{scope}{}", signature.ident),
        "start":span.start().line, "end":span.end().line,
        "signature":text(source, signature.span().start(), signature.span().end()),
        "header":text(source, span.start(), body.unwrap_or(span).start())})
}

#[cfg(feature = "syntax-syn")]
fn items(source: &str, nodes: &[syn::Item], scope: &str, output: &mut Vec<Value>) {
    use syn::spanned::Spanned;
    for item in nodes {
        match item {
            syn::Item::Fn(function) => output.push(declaration(
                source,
                function.span(),
                &function.sig,
                Some(function.block.brace_token.span.open()),
                scope,
            )),
            syn::Item::Mod(module) => {
                if let Some((_, children)) = &module.content {
                    items(
                        source,
                        children,
                        &format!("{scope}{}::", module.ident),
                        output,
                    );
                }
            }
            syn::Item::Trait(trait_item) => {
                for child in &trait_item.items {
                    if let syn::TraitItem::Fn(function) = child {
                        let mut row = declaration(
                            source,
                            function.span(),
                            &function.sig,
                            function.default.as_ref().map(|b| b.brace_token.span.open()),
                            &format!("{scope}{}::", trait_item.ident),
                        );
                        if function.default.is_none() {
                            row["header"] =
                                text(source, function.span().start(), function.span().end()).into();
                        }
                        output.push(row);
                    }
                }
            }
            syn::Item::Impl(implementation) => {
                for child in &implementation.items {
                    if let syn::ImplItem::Fn(function) = child {
                        output.push(declaration(
                            source,
                            function.span(),
                            &function.sig,
                            Some(function.block.brace_token.span.open()),
                            &format!("{scope}impl::"),
                        ));
                    }
                }
            }
            // Macro expansion and non-function declarations are deliberately unqualified.
            _ => {}
        }
    }
}

#[cfg(all(test, feature = "syntax-syn"))]
mod tests {
    use super::*;

    #[test]
    fn nested_signatures_include_attributes_visibility_and_where_clauses() {
        let source = "mod nested {\n/// Docs\n#[inline]\npub async fn café<T>(x: T) -> T\nwhere T: Clone { x }\n}\ntrait Work { fn run(&self); fn done(&self) { } }\nimpl Work for Thing { fn run(&self) { let body = 1; } }";
        let parsed = extract(source);
        let rows = parsed["declarations"].as_array().unwrap();
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0]["name"], "nested::café");
        let header = rows[0]["header"].as_str().unwrap();
        assert!(header.starts_with("/// Docs"));
        assert!(header.contains("#[inline]"));
        assert!(header.contains("pub async fn café<T>"));
        assert!(header.contains("where T: Clone"));
        assert!(!rows[3]["header"].as_str().unwrap().contains("let body"));
    }

    #[test]
    fn malformed_input_falls_back_without_mutation() {
        let source = "pub fn incomplete( [REDACTED_SECRET]";
        let result = extract(source);
        assert_eq!(result["status"], "fallback");
        assert_eq!(result["content"], source);
    }

    #[test]
    fn macros_are_not_expanded_or_reported_as_resolved_calls() {
        let source = "make_functions!();\nfn safe() { let token = \"[REDACTED_SECRET]\"; }";
        let result = extract(source);
        assert_eq!(result["declarations"].as_array().unwrap().len(), 1);
        assert_eq!(result, extract(source));
        assert!(
            !result["declarations"][0]["header"]
                .as_str()
                .unwrap()
                .contains("token")
        );
    }

    #[test]
    fn unicode_columns_preserve_exact_signatures_without_prior_body_text() {
        let result = extract("pub fn café<T>(x: T) -> T { x }");
        assert_eq!(
            result["declarations"][0]["signature"],
            "fn café<T>(x: T) -> T"
        );
        let result = extract("fn f() { let s = \"世界\"; } fn next() {}");
        assert_eq!(result["declarations"][1]["signature"], "fn next()");
        assert_eq!(result["declarations"][1]["header"], "fn next() ");
    }
}
