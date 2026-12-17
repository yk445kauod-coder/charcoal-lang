//! Web/DOM natives. The browser host renders the HTML, sets the title/CSS,
//! handles routing, localStorage and fetch callbacks. Native hosts reject
//! these calls with a clear error instead of silently dropping the effect.

use cortex_vm::{RuntimeError, Value, Vm, WebRequest};

use crate::text_arg;

fn require_web(vm: &mut Vm, name: &str) -> Result<(), RuntimeError> {
    if vm.host().supports_web() {
        return Ok(());
    }
    Err(vm.runtime_error(
        "CTX302",
        format!("{name} requires the web target; build with `cortex build --emit web`"),
        format!("{name} يتطلب هدف الويب؛ ابنِ باستخدام `cortex build --emit web`"),
    ))
}

pub fn render(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let html = text_arg(vm, args, 0, "web_render")?;
    require_web(vm, "web_render")?;
    vm.host().web_render(&html);
    Ok(Value::Null)
}

pub fn title(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let title = text_arg(vm, args, 0, "web_title")?;
    require_web(vm, "web_title")?;
    vm.host().web_title(&title);
    Ok(Value::Null)
}

pub fn css(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let css = text_arg(vm, args, 0, "web_css")?;
    require_web(vm, "web_css")?;
    vm.host().web_css(&css);
    Ok(Value::Null)
}

pub fn route(vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    require_web(vm, "web_route")?;
    let route = vm.host().web_route();
    Ok(vm.alloc_string(route))
}

pub fn storage_get(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let key = text_arg(vm, args, 0, "web_storage_get")?;
    require_web(vm, "web_storage_get")?;
    match vm.host().web_storage_get(&key) {
        Some(value) => Ok(vm.alloc_string(value)),
        None => Ok(Value::Null),
    }
}

pub fn storage_set(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let key = text_arg(vm, args, 0, "web_storage_set")?;
    let value = text_arg(vm, args, 1, "web_storage_set")?;
    require_web(vm, "web_storage_set")?;
    vm.host().web_storage_set(&key, &value);
    Ok(Value::Null)
}

pub fn fetch(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let url = text_arg(vm, args, 0, "web_fetch")?;
    let on_success = text_arg(vm, args, 1, "web_fetch")?;
    // Two-argument form keeps the old behaviour: both outcomes go to one handler.
    let on_error = if args.len() >= 3 {
        text_arg(vm, args, 2, "web_fetch")?
    } else {
        on_success.clone()
    };
    require_web(vm, "web_fetch")?;
    vm.host().web_fetch(&url, &on_success, &on_error);
    Ok(Value::Null)
}

pub fn post(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let url = text_arg(vm, args, 0, "web_post")?;
    let body = text_arg(vm, args, 1, "web_post")?;
    let on_success = text_arg(vm, args, 2, "web_post")?;
    let on_error = if args.len() >= 4 {
        text_arg(vm, args, 3, "web_post")?
    } else {
        on_success.clone()
    };
    require_web(vm, "web_post")?;
    vm.host().web_request(WebRequest {
        method: "POST",
        url: &url,
        headers: "{}",
        body: &body,
        timeout_ms: 0,
        on_success: &on_success,
        on_error: &on_error,
    });
    Ok(Value::Null)
}

pub fn request(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let method = text_arg(vm, args, 0, "web_request")?.to_ascii_uppercase();
    if !matches!(
        method.as_str(),
        "GET" | "POST" | "PUT" | "PATCH" | "DELETE" | "HEAD"
    ) {
        return Err(vm.runtime_error(
            "CTX302",
            "web_request method must be GET, POST, PUT, PATCH, DELETE or HEAD",
            "طريقة web_request يجب أن تكون GET أو POST أو PUT أو PATCH أو DELETE أو HEAD",
        ));
    }
    let url = text_arg(vm, args, 1, "web_request")?;
    let headers = text_arg(vm, args, 2, "web_request")?;
    let body = text_arg(vm, args, 3, "web_request")?;
    let timeout = match args.get(4) {
        Some(Value::Int(ms)) if *ms >= 0 => (*ms).min(u32::MAX as i64) as u32,
        Some(_) => {
            return Err(vm.runtime_error(
                "CTX302",
                "web_request timeout must be a non-negative integer",
                "مهلة web_request يجب أن تكون عددًا صحيحًا غير سالب",
            ));
        }
        None => 0,
    };
    let on_success = text_arg(vm, args, 5, "web_request")?;
    let on_error = if args.len() >= 7 {
        text_arg(vm, args, 6, "web_request")?
    } else {
        on_success.clone()
    };
    require_web(vm, "web_request")?;
    vm.host().web_request(WebRequest {
        method: &method,
        url: &url,
        headers: &headers,
        body: &body,
        timeout_ms: timeout,
        on_success: &on_success,
        on_error: &on_error,
    });
    Ok(Value::Null)
}
