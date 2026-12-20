//! Jinja-compatible templates through `minijinja`.
//!
//! Templates can only read values from the context and files below the
//! template root. They cannot call host functions or access the VM.

use std::path::{Component, Path, PathBuf};

use cortex_vm::{RuntimeError, Value, Vm};
use minijinja::{AutoEscape, Environment, ErrorKind, UndefinedBehavior};

use crate::encoding::{from_json, to_json};
use crate::{text_arg, type_error};

const MAX_TEMPLATE_BYTES: usize = 4 * 1024 * 1024;
const MAX_OUTPUT_BYTES: usize = 16 * 1024 * 1024;

fn template_error(vm: &Vm, error: impl std::fmt::Display) -> RuntimeError {
    vm.runtime_error(
        "CTX315",
        format!("template error: {error}"),
        "خطأ في القالب",
    )
}

fn read_template(vm: &Vm, path: &str) -> Result<String, RuntimeError> {
    let resolved = match cortex_vm::sandbox::root() {
        Some(root) => cortex_vm::sandbox::resolve_read(&root, path)
            .map_err(|error| vm.runtime_error("CTX315", error, "مسار القالب خارج العزل"))?,
        None => PathBuf::from(path),
    };
    let metadata = std::fs::metadata(&resolved).map_err(|error| {
        vm.runtime_error(
            "CTX315",
            format!("cannot read template {path}: {error}"),
            "تعذّر قراءة القالب",
        )
    })?;
    if metadata.len() > MAX_TEMPLATE_BYTES as u64 {
        return Err(vm.runtime_error(
            "CTX315",
            format!("template {path} exceeds the 4 MiB limit"),
            "القالب أكبر من الحد المسموح",
        ));
    }
    std::fs::read_to_string(&resolved).map_err(|error| {
        vm.runtime_error(
            "CTX315",
            format!("cannot read template {path}: {error}"),
            "تعذّر قراءة القالب",
        )
    })
}

fn options(vm: &Vm, value: Option<&Value>) -> (bool, String) {
    let Some(Value::Obj(id)) = value else {
        return (true, "template".to_string());
    };
    let cortex_vm::Object::Dict(dict) = vm.heap_get(*id) else {
        return (true, "template".to_string());
    };
    let mut autoescape = true;
    let mut name = "template".to_string();
    for (key, value) in dict.iter() {
        let Some(key) = crate::collections::text_value(vm, *key) else {
            continue;
        };
        match key.as_str() {
            "autoescape" => autoescape = matches!(value, Value::Bool(true)),
            "name" => {
                if let Some(text) = crate::collections::text_value(vm, *value) {
                    name = text;
                }
            }
            _ => {}
        }
    }
    (autoescape, name)
}

fn environment(name: &str, autoescape: bool) -> Environment<'static> {
    let mut env = Environment::new();
    env.set_undefined_behavior(UndefinedBehavior::Strict);
    env.set_recursion_limit(128);
    let escaped_name = name.to_string();
    env.set_auto_escape_callback(move |_| {
        if autoescape && (escaped_name.ends_with(".html") || escaped_name == "template") {
            AutoEscape::Html
        } else {
            AutoEscape::None
        }
    });
    env
}

fn render_source(
    vm: &mut Vm,
    source: &str,
    context: Value,
    autoescape: bool,
    name: &str,
) -> Result<Value, RuntimeError> {
    let context = to_json(vm, context)?;
    let mut env = environment(name, autoescape);
    env.add_template_owned(name.to_string(), source.to_string())
        .map_err(|error| template_error(vm, error))?;
    let template = env
        .get_template(name)
        .map_err(|error| template_error(vm, error))?;
    let rendered = template
        .render(minijinja::value::Value::from_serialize(&context))
        .map_err(|error| template_error(vm, error))?;
    if rendered.len() > MAX_OUTPUT_BYTES {
        return Err(vm.runtime_error(
            "CTX315",
            "rendered template exceeds the 16 MiB limit",
            "ناتج القالب أكبر من الحد المسموح",
        ));
    }
    Ok(vm.alloc_string(rendered))
}

/// `template_render(source, context[, options])`
pub fn render(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let source = text_arg(vm, args, 0, "template_render")?;
    if source.len() > MAX_TEMPLATE_BYTES {
        return Err(vm.runtime_error(
            "CTX315",
            "template source exceeds the 4 MiB limit",
            "القالب أكبر من الحد المسموح",
        ));
    }
    let context = *args
        .get(1)
        .ok_or_else(|| type_error(vm, "template_render expects a context"))?;
    let (autoescape, name) = options(vm, args.get(2));
    render_source(vm, &source, context, autoescape, &name)
}

/// `template_render_file(path, context[, options])`
pub fn render_file(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let path = text_arg(vm, args, 0, "template_render_file")?;
    let source = read_template(vm, &path)?;
    let context = *args
        .get(1)
        .ok_or_else(|| type_error(vm, "template_render_file expects a context"))?;
    let (autoescape, mut name) = options(vm, args.get(2));
    if name == "template" {
        name = path.clone();
    }
    render_source(vm, &source, context, autoescape, &name)
}

fn safe_root(vm: &Vm, root: &str) -> Result<PathBuf, RuntimeError> {
    let path = Path::new(root);
    if path
        .components()
        .any(|part| matches!(part, Component::ParentDir))
    {
        return Err(vm.runtime_error(
            "CTX315",
            "template root must not contain '..'",
            "جذر القوالب لا يحتوي على '..'",
        ));
    }
    std::fs::canonicalize(path).map_err(|error| {
        vm.runtime_error(
            "CTX315",
            format!("cannot resolve template root {root}: {error}"),
            "تعذّر resolve جذر القوالب",
        )
    })
}

/// `template_render_dir(root, name, context[, options])` supports `include`,
/// `extends` and `import` below `root`.
pub fn render_dir(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let root = text_arg(vm, args, 0, "template_render_dir")?;
    let name = text_arg(vm, args, 1, "template_render_dir")?;
    let context = *args
        .get(2)
        .ok_or_else(|| type_error(vm, "template_render_dir expects a context"))?;
    let root = safe_root(vm, &root)?;
    let context = to_json(vm, context)?;
    let (autoescape, _) = options(vm, args.get(3));
    let mut env = environment(&name, autoescape);
    let loader_root = root.clone();
    env.set_loader(move |requested| {
        let requested = Path::new(requested);
        if requested.is_absolute()
            || requested
                .components()
                .any(|part| matches!(part, Component::ParentDir))
        {
            return Ok(None);
        }
        let target = loader_root.join(requested);
        let canonical = match std::fs::canonicalize(&target) {
            Ok(path) => path,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => {
                return Err(minijinja::Error::new(
                    ErrorKind::InvalidOperation,
                    format!("cannot read template: {error}"),
                ));
            }
        };
        if !canonical.starts_with(&loader_root) {
            return Ok(None);
        }
        let metadata = std::fs::metadata(&canonical).map_err(|error| {
            minijinja::Error::new(ErrorKind::InvalidOperation, error.to_string())
        })?;
        if metadata.len() > MAX_TEMPLATE_BYTES as u64 {
            return Err(minijinja::Error::new(
                ErrorKind::InvalidOperation,
                "template exceeds the 4 MiB limit",
            ));
        }
        match std::fs::read_to_string(canonical) {
            Ok(source) => Ok(Some(source)),
            Err(error) => Err(minijinja::Error::new(
                ErrorKind::InvalidOperation,
                format!("cannot read template: {error}"),
            )),
        }
    });
    let template = env
        .get_template(&name)
        .map_err(|error| template_error(vm, error))?;
    let rendered = template
        .render(minijinja::value::Value::from_serialize(&context))
        .map_err(|error| template_error(vm, error))?;
    if rendered.len() > MAX_OUTPUT_BYTES {
        return Err(vm.runtime_error(
            "CTX315",
            "rendered template exceeds the 16 MiB limit",
            "ناتج القالب أكبر من الحد المسموح",
        ));
    }
    Ok(vm.alloc_string(rendered))
}

/// `template_context(value)` converts any Cortex value to a JSON context and
/// back; useful for checking that a value is template-safe.
pub fn context(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let value = *args
        .first()
        .ok_or_else(|| type_error(vm, "template_context expects a value"))?;
    let json = to_json(vm, value)?;
    from_json(vm, &json)
}
