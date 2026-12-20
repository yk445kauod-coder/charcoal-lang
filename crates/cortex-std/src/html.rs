//! HTML parsing and CSS selection with `scraper`.

use cortex_vm::{DictValue, Object, RuntimeError, Value, Vm};

use crate::text_arg;

const MAX_HTML_BYTES: usize = 16 * 1024 * 1024;

fn check_size(vm: &Vm, html: &str) -> Result<(), RuntimeError> {
    if html.len() > MAX_HTML_BYTES {
        return Err(vm.runtime_error(
            "CTX316",
            "HTML input exceeds the 16 MiB limit",
            "مستند HTML أكبر من الحد المسموح",
        ));
    }
    Ok(())
}

fn selector_error(vm: &Vm, selector: &str, error: impl std::fmt::Display) -> RuntimeError {
    vm.runtime_error(
        "CTX316",
        format!("invalid CSS selector {selector:?}: {error}"),
        "محدد CSS غير صالح",
    )
}

#[cfg(not(target_arch = "wasm32"))]
fn matches(
    vm: &mut Vm,
    html: &str,
    selector: &str,
) -> Result<Vec<(String, Vec<(String, String)>, String, String)>, RuntimeError> {
    use scraper::{Html, Selector};
    check_size(vm, html)?;
    let document = Html::parse_document(html);
    let selector =
        Selector::parse(selector).map_err(|error| selector_error(vm, selector, error))?;
    Ok(document
        .select(&selector)
        .map(|element| {
            let value = element.value();
            (
                value.name().to_string(),
                value
                    .attrs()
                    .map(|(name, value)| (name.to_string(), value.to_string()))
                    .collect(),
                element.text().collect::<String>(),
                element.html(),
            )
        })
        .collect())
}

#[cfg(target_arch = "wasm32")]
fn matches(
    vm: &mut Vm,
    _html: &str,
    _selector: &str,
) -> Result<Vec<(String, Vec<(String, String)>, String, String)>, RuntimeError> {
    Err(vm.runtime_error(
        "CTX311",
        "HTML parsing is not available on wasm",
        "تحليل HTML غير متاح على wasm",
    ))
}

fn string(vm: &mut Vm, text: impl Into<String>) -> Value {
    vm.alloc_string(text.into())
}

fn node_dict(
    vm: &mut Vm,
    tag: String,
    attrs: Vec<(String, String)>,
    text: String,
    html: String,
) -> Value {
    let attrs = attrs
        .into_iter()
        .map(|(name, value)| (string(vm, name), string(vm, value)))
        .collect();
    let attrs = vm.alloc_object_value(Object::Dict(DictValue::new(attrs)));
    let entries = vec![
        (string(vm, "tag"), string(vm, tag)),
        (string(vm, "attrs"), attrs),
        (string(vm, "text"), string(vm, text)),
        (string(vm, "html"), string(vm, html)),
    ];
    vm.alloc_object_value(Object::Dict(DictValue::new(entries)))
}

/// `html_select(html, selector)` returns `[{tag, attrs, text, html}]`.
pub fn select(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let html = text_arg(vm, args, 0, "html_select")?;
    let selector = text_arg(vm, args, 1, "html_select")?;
    let nodes = matches(vm, &html, &selector)?;
    let mut out = Vec::with_capacity(nodes.len());
    for (tag, attrs, text, markup) in nodes {
        out.push(node_dict(vm, tag, attrs, text, markup));
    }
    Ok(vm.alloc_object_value(Object::List(out)))
}

/// `html_select_text(html, selector)` returns the text of each match.
pub fn select_text(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let html = text_arg(vm, args, 0, "html_select_text")?;
    let selector = text_arg(vm, args, 1, "html_select_text")?;
    let nodes = matches(vm, &html, &selector)?;
    let out = nodes
        .into_iter()
        .map(|(_, _, text, _)| string(vm, text))
        .collect();
    Ok(vm.alloc_object_value(Object::List(out)))
}

/// `html_select_attr(html, selector, attribute)` returns each match's
/// attribute, or null when the attribute is absent.
pub fn select_attr(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let html = text_arg(vm, args, 0, "html_select_attr")?;
    let selector = text_arg(vm, args, 1, "html_select_attr")?;
    let attribute = text_arg(vm, args, 2, "html_select_attr")?;
    let nodes = matches(vm, &html, &selector)?;
    let mut out = Vec::with_capacity(nodes.len());
    for (_, attrs, _, _) in nodes {
        match attrs.into_iter().find(|(name, _)| name == &attribute) {
            Some((_, value)) => out.push(string(vm, value)),
            None => out.push(Value::Null),
        }
    }
    Ok(vm.alloc_object_value(Object::List(out)))
}

/// `html_text(html)` returns the document text with whitespace collapsed.
pub fn text(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let html = text_arg(vm, args, 0, "html_text")?;
    check_size(vm, &html)?;
    let nodes = matches(vm, &html, "body")?;
    let text = nodes
        .into_iter()
        .next()
        .map(|(_, _, text, _)| text)
        .unwrap_or_default();
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    Ok(string(vm, collapsed))
}
