//! Canvas natives backed by the real 2D engine (`cortex-graphics`).
//!
//! Shapes and paths are anti-aliased, text is shaped (Arabic included) and
//! images are decoded/edited with the `image` crate. The old pixel-level
//! helpers (`canvas_pixel`, `canvas_get`, ...) keep working on top of it.

use cortex_vm::{Graphics, Object, RuntimeError, Value, Vm};

use crate::type_error;

const MAX_SIDE: i64 = 4096;
const MAX_BYTES: usize = 64 * 1024 * 1024;
const MAX_BLUR_SIGMA: f32 = 100.0;

fn int_arg(vm: &Vm, args: &[Value], index: usize, name: &str) -> Result<i64, RuntimeError> {
    match args.get(index) {
        Some(Value::Int(value)) => Ok(*value),
        Some(Value::Float(value)) if value.fract() == 0.0 => Ok(*value as i64),
        _ => Err(type_error(vm, &format!("{name} expects an integer"))),
    }
}

fn float_arg(vm: &Vm, args: &[Value], index: usize, name: &str) -> Result<f32, RuntimeError> {
    match args.get(index) {
        Some(Value::Int(value)) => Ok(*value as f32),
        Some(Value::Float(value)) => Ok(*value as f32),
        _ => Err(type_error(vm, &format!("{name} expects a number"))),
    }
}

fn color_component(vm: &Vm, args: &[Value], index: usize, name: &str) -> Result<u8, RuntimeError> {
    match args.get(index) {
        Some(Value::Int(value)) => Ok((*value).clamp(0, 255) as u8),
        Some(Value::Float(value)) if value.fract() == 0.0 => Ok(*value as i64 as u8),
        _ => Err(vm.runtime_error(
            "CTX302",
            format!(
                "{name}: argument {} must be an integer or a colour string; got {}",
                index + 1,
                args.get(index)
                    .map_or("nothing", |_| "a value of another type")
            ),
            format!(
                "{name}: الوسيط {} يجب أن يكون عددًا صحيحًا أو نص لون",
                index + 1
            ),
        )),
    }
}

fn named_color(name: &str) -> Option<[u8; 4]> {
    Some(match name.to_ascii_lowercase().as_str() {
        "transparent" => [0, 0, 0, 0],
        "black" => [0, 0, 0, 255],
        "white" => [255, 255, 255, 255],
        "red" => [255, 0, 0, 255],
        "green" => [0, 128, 0, 255],
        "lime" => [0, 255, 0, 255],
        "blue" => [0, 0, 255, 255],
        "yellow" => [255, 255, 0, 255],
        "cyan" | "aqua" => [0, 255, 255, 255],
        "magenta" | "fuchsia" => [255, 0, 255, 255],
        "gray" | "grey" => [128, 128, 128, 255],
        "orange" => [255, 165, 0, 255],
        "purple" => [128, 0, 128, 255],
        _ => return None,
    })
}

/// Accepts `#rgb`, `#rrggbb`, `#rrggbbaa` or a common colour name.
pub(crate) fn parse_color_text(text: &str) -> Option<[u8; 4]> {
    if let Some(named) = named_color(text) {
        return Some(named);
    }
    let hex = text.strip_prefix('#')?;
    let digit = |ch: char| ch.to_digit(16).map(|value| value as u8);
    let bytes: Vec<u8> = hex.chars().map(digit).collect::<Option<_>>()?;
    match bytes.as_slice() {
        [r, g, b] => Some([r * 17, g * 17, b * 17, 255]),
        [r, g, b, a] => Some([*r, *g, *b, *a]),
        [r1, r2, g1, g2, b1, b2] => Some([r1 * 16 + r2, g1 * 16 + g2, b1 * 16 + b2, 255]),
        [r1, r2, g1, g2, b1, b2, a1, a2] => {
            Some([r1 * 16 + r2, g1 * 16 + g2, b1 * 16 + b2, a1 * 16 + a2])
        }
        _ => None,
    }
}

fn color(vm: &Vm, args: &[Value], start: usize, name: &str) -> Result<[u8; 4], RuntimeError> {
    if let Some(Value::Obj(id)) = args.get(start)
        && let Object::Str(text) = vm.heap_get(*id)
    {
        return parse_color_text(text).ok_or_else(|| {
            vm.runtime_error(
                "CTX302",
                format!(
                    "{name}: argument {} is not a colour; use #rgb, #rrggbb, #rrggbbaa or a name like red",
                    start + 1
                ),
                format!(
                    "{name}: الوسيط {} ليس لونًا؛ استخدم #rrggbb أو اسمًا مثل red",
                    start + 1
                ),
            )
        });
    }
    Ok([
        color_component(vm, args, start, name)?,
        color_component(vm, args, start + 1, name)?,
        color_component(vm, args, start + 2, name)?,
        color_component(vm, args, start + 3, name)?,
    ])
}

pub fn color_hex(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = crate::text_arg(vm, args, 0, "color_hex")?;
    let color = parse_color_text(&text).ok_or_else(|| {
        vm.runtime_error(
            "CTX302",
            "color_hex expects #rgb, #rrggbb, #rrggbbaa or a colour name",
            "color_hex يتوقع #rrggbb أو اسم لون",
        )
    })?;
    Ok(color_list(vm, color))
}

fn graphics<'a>(vm: &'a mut Vm, name: &str) -> Result<&'a mut Graphics, RuntimeError> {
    if vm.graphics().is_none() {
        return Err(type_error(
            vm,
            &format!("{name} needs canvas_new(width, height) first"),
        ));
    }
    Ok(vm.graphics_mut().expect("graphics was checked"))
}

fn list_arg(vm: &Vm, args: &[Value], index: usize, name: &str) -> Result<Vec<Value>, RuntimeError> {
    match args.get(index) {
        Some(Value::Obj(id)) => match vm.heap_get(*id) {
            Object::List(items) => Ok(items.clone()),
            _ => Err(type_error(vm, &format!("{name} expects a list"))),
        },
        _ => Err(type_error(vm, &format!("{name} expects a list"))),
    }
}

fn number_of(vm: &Vm, value: &Value, name: &str) -> Result<f32, RuntimeError> {
    match value {
        Value::Int(v) => Ok(*v as f32),
        Value::Float(v) => Ok(*v as f32),
        _ => Err(type_error(vm, &format!("{name} expects numbers"))),
    }
}

fn image_id(vm: &Vm, args: &[Value], index: usize, name: &str) -> Result<usize, RuntimeError> {
    let id = int_arg(vm, args, index, name)?;
    if id < 0 {
        return Err(type_error(vm, &format!("{name} expects a valid image id")));
    }
    Ok(id as usize)
}

fn image_value(id: Option<usize>) -> Value {
    Value::Int(id.map(|i| i as i64).unwrap_or(-1))
}

fn color_list(vm: &mut Vm, color: [u8; 4]) -> Value {
    vm.alloc_object_value(Object::List(vec![
        Value::Int(color[0] as i64),
        Value::Int(color[1] as i64),
        Value::Int(color[2] as i64),
        Value::Int(color[3] as i64),
    ]))
}

pub fn new_canvas(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let width = int_arg(vm, args, 0, "canvas_new")?;
    let height = int_arg(vm, args, 1, "canvas_new")?;
    if width <= 0 || height <= 0 || width > MAX_SIDE || height > MAX_SIDE {
        return Err(vm.runtime_error(
            "CTX314",
            format!("canvas size must be between 1 and {MAX_SIDE}"),
            "حجم اللوحة غير صالح",
        ));
    }
    if (width as usize) * (height as usize) * 4 > MAX_BYTES {
        return Err(vm.runtime_error("CTX314", "canvas is too large", "اللوحة كبيرة جدًا"));
    }
    vm.canvas_new(width as u32, height as u32);
    Ok(Value::Null)
}

pub fn width(vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Int(
        vm.graphics().map(|g| g.width() as i64).unwrap_or(0),
    ))
}

pub fn height(vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Int(
        vm.graphics().map(|g| g.height() as i64).unwrap_or(0),
    ))
}

pub fn clear(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let fill = color(vm, args, 0, "canvas_clear")?;
    graphics(vm, "canvas_clear")?.clear(fill);
    Ok(Value::Null)
}

pub fn pixel(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let x = int_arg(vm, args, 0, "canvas_pixel")?;
    let y = int_arg(vm, args, 1, "canvas_pixel")?;
    let fill = color(vm, args, 2, "canvas_pixel")?;
    graphics(vm, "canvas_pixel")?.pixel(x as i32, y as i32, fill);
    Ok(Value::Null)
}

pub fn get(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let x = int_arg(vm, args, 0, "canvas_get")?;
    let y = int_arg(vm, args, 1, "canvas_get")?;
    let pixel = vm.graphics().and_then(|g| g.get(x as i32, y as i32));
    match pixel {
        Some(color) => Ok(color_list(vm, color)),
        None => Ok(Value::Null),
    }
}

pub fn line(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let x1 = float_arg(vm, args, 0, "canvas_line")?;
    let y1 = float_arg(vm, args, 1, "canvas_line")?;
    let x2 = float_arg(vm, args, 2, "canvas_line")?;
    let y2 = float_arg(vm, args, 3, "canvas_line")?;
    let fill = color(vm, args, 4, "canvas_line")?;
    graphics(vm, "canvas_line")?.line(x1, y1, x2, y2, fill);
    Ok(Value::Null)
}

pub fn rect(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let x = float_arg(vm, args, 0, "canvas_rect")?;
    let y = float_arg(vm, args, 1, "canvas_rect")?;
    let w = float_arg(vm, args, 2, "canvas_rect")?.max(0.0);
    let h = float_arg(vm, args, 3, "canvas_rect")?.max(0.0);
    let fill = color(vm, args, 4, "canvas_rect")?;
    graphics(vm, "canvas_rect")?.rect(x, y, w, h, fill);
    Ok(Value::Null)
}

pub fn fill_rect(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let x = float_arg(vm, args, 0, "canvas_fill_rect")?;
    let y = float_arg(vm, args, 1, "canvas_fill_rect")?;
    let w = float_arg(vm, args, 2, "canvas_fill_rect")?.max(0.0);
    let h = float_arg(vm, args, 3, "canvas_fill_rect")?.max(0.0);
    let fill = color(vm, args, 4, "canvas_fill_rect")?;
    graphics(vm, "canvas_fill_rect")?.fill_rect(x, y, w, h, fill);
    Ok(Value::Null)
}

pub fn circle(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let cx = float_arg(vm, args, 0, "canvas_circle")?;
    let cy = float_arg(vm, args, 1, "canvas_circle")?;
    let r = float_arg(vm, args, 2, "canvas_circle")?.max(0.0);
    let fill = color(vm, args, 3, "canvas_circle")?;
    graphics(vm, "canvas_circle")?.circle(cx, cy, r, fill);
    Ok(Value::Null)
}

pub fn fill_circle(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let cx = float_arg(vm, args, 0, "canvas_fill_circle")?;
    let cy = float_arg(vm, args, 1, "canvas_fill_circle")?;
    let r = float_arg(vm, args, 2, "canvas_fill_circle")?.max(0.0);
    let fill = color(vm, args, 3, "canvas_fill_circle")?;
    graphics(vm, "canvas_fill_circle")?.fill_circle(cx, cy, r, fill);
    Ok(Value::Null)
}

pub fn ellipse(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let cx = float_arg(vm, args, 0, "canvas_ellipse")?;
    let cy = float_arg(vm, args, 1, "canvas_ellipse")?;
    let rx = float_arg(vm, args, 2, "canvas_ellipse")?.max(0.0);
    let ry = float_arg(vm, args, 3, "canvas_ellipse")?.max(0.0);
    let fill = color(vm, args, 4, "canvas_ellipse")?;
    graphics(vm, "canvas_ellipse")?.ellipse(cx, cy, rx, ry, fill);
    Ok(Value::Null)
}

pub fn round_rect(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let x = float_arg(vm, args, 0, "canvas_round_rect")?;
    let y = float_arg(vm, args, 1, "canvas_round_rect")?;
    let w = float_arg(vm, args, 2, "canvas_round_rect")?.max(0.0);
    let h = float_arg(vm, args, 3, "canvas_round_rect")?.max(0.0);
    let r = float_arg(vm, args, 4, "canvas_round_rect")?.max(0.0);
    let fill = color(vm, args, 5, "canvas_round_rect")?;
    graphics(vm, "canvas_round_rect")?.round_rect(x, y, w, h, r, fill);
    Ok(Value::Null)
}

pub fn polygon(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let items = list_arg(vm, args, 0, "canvas_polygon")?;
    let fill = color(vm, args, 1, "canvas_polygon")?;
    let mut points = Vec::with_capacity(items.len());
    for item in &items {
        let pair = match item {
            Value::Obj(id) => match vm.heap_get(*id) {
                Object::List(values) => values.clone(),
                _ => return Err(type_error(vm, "canvas_polygon expects [x, y] points")),
            },
            _ => return Err(type_error(vm, "canvas_polygon expects [x, y] points")),
        };
        if pair.len() < 2 {
            return Err(type_error(vm, "canvas_polygon expects [x, y] points"));
        }
        points.push((
            number_of(vm, &pair[0], "canvas_polygon")?,
            number_of(vm, &pair[1], "canvas_polygon")?,
        ));
    }
    graphics(vm, "canvas_polygon")?.polygon(&points, fill);
    Ok(Value::Null)
}

const MAX_FONT_SIZE: f32 = 1024.0;

fn font_size_arg(vm: &Vm, args: &[Value], index: usize, name: &str) -> Result<f32, RuntimeError> {
    let size = float_arg(vm, args, index, name)?;
    if !size.is_finite() || !(1.0..=MAX_FONT_SIZE).contains(&size) {
        return Err(vm.runtime_error(
            "CTX302",
            format!("{name} font size must be between 1 and {MAX_FONT_SIZE}"),
            format!("{name} حجم الخط يجب أن يكون بين 1 و{MAX_FONT_SIZE}"),
        ));
    }
    Ok(size)
}

pub fn text(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let content = crate::text_arg(vm, args, 0, "canvas_text")?;
    let x = float_arg(vm, args, 1, "canvas_text")?;
    let y = float_arg(vm, args, 2, "canvas_text")?;
    let size = font_size_arg(vm, args, 3, "canvas_text")?;
    let fill = color(vm, args, 4, "canvas_text")?;
    let width = graphics(vm, "canvas_text")?.text(&content, x, y, size, fill);
    Ok(Value::Float(width as f64))
}

pub fn text_width(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let content = crate::text_arg(vm, args, 0, "canvas_text_width")?;
    let size = font_size_arg(vm, args, 1, "canvas_text_width")?;
    let width = graphics(vm, "canvas_text_width")?.text_width(&content, size);
    Ok(Value::Float(width as f64))
}

pub fn text_height(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let content = crate::text_arg(vm, args, 0, "canvas_text_height")?;
    let size = font_size_arg(vm, args, 1, "canvas_text_height")?;
    let height = graphics(vm, "canvas_text_height")?.text_height(&content, size);
    Ok(Value::Float(height as f64))
}

pub fn push(vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    graphics(vm, "canvas_push")?.push();
    Ok(Value::Null)
}

pub fn pop(vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    graphics(vm, "canvas_pop")?.pop();
    Ok(Value::Null)
}

pub fn translate(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let dx = float_arg(vm, args, 0, "canvas_translate")?;
    let dy = float_arg(vm, args, 1, "canvas_translate")?;
    graphics(vm, "canvas_translate")?.translate(dx, dy);
    Ok(Value::Null)
}

pub fn scale(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let sx = float_arg(vm, args, 0, "canvas_scale")?;
    let sy = float_arg(vm, args, 1, "canvas_scale")?;
    graphics(vm, "canvas_scale")?.scale(sx, sy);
    Ok(Value::Null)
}

pub fn rotate(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let degrees = float_arg(vm, args, 0, "canvas_rotate")?;
    graphics(vm, "canvas_rotate")?.rotate(degrees);
    Ok(Value::Null)
}

pub fn path_begin(vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    graphics(vm, "canvas_path_begin")?.path_begin();
    Ok(Value::Null)
}

pub fn move_to(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let x = float_arg(vm, args, 0, "canvas_move_to")?;
    let y = float_arg(vm, args, 1, "canvas_move_to")?;
    graphics(vm, "canvas_move_to")?.move_to(x, y);
    Ok(Value::Null)
}

pub fn line_to(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let x = float_arg(vm, args, 0, "canvas_line_to")?;
    let y = float_arg(vm, args, 1, "canvas_line_to")?;
    graphics(vm, "canvas_line_to")?.line_to(x, y);
    Ok(Value::Null)
}

pub fn quad_to(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let cx = float_arg(vm, args, 0, "canvas_quad_to")?;
    let cy = float_arg(vm, args, 1, "canvas_quad_to")?;
    let x = float_arg(vm, args, 2, "canvas_quad_to")?;
    let y = float_arg(vm, args, 3, "canvas_quad_to")?;
    graphics(vm, "canvas_quad_to")?.quad_to(cx, cy, x, y);
    Ok(Value::Null)
}

pub fn cubic_to(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let c1x = float_arg(vm, args, 0, "canvas_cubic_to")?;
    let c1y = float_arg(vm, args, 1, "canvas_cubic_to")?;
    let c2x = float_arg(vm, args, 2, "canvas_cubic_to")?;
    let c2y = float_arg(vm, args, 3, "canvas_cubic_to")?;
    let x = float_arg(vm, args, 4, "canvas_cubic_to")?;
    let y = float_arg(vm, args, 5, "canvas_cubic_to")?;
    graphics(vm, "canvas_cubic_to")?.cubic_to(c1x, c1y, c2x, c2y, x, y);
    Ok(Value::Null)
}

pub fn path_close(vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    graphics(vm, "canvas_path_close")?.close();
    Ok(Value::Null)
}

pub fn fill(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let color = color(vm, args, 0, "canvas_fill")?;
    graphics(vm, "canvas_fill")?.fill(color);
    Ok(Value::Null)
}

pub fn stroke(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let width = float_arg(vm, args, 0, "canvas_stroke")?.max(0.0);
    let color = color(vm, args, 1, "canvas_stroke")?;
    graphics(vm, "canvas_stroke")?.stroke(width, color);
    Ok(Value::Null)
}

pub fn image_load(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let path = crate::text_arg(vm, args, 0, "canvas_image_load")?;
    let path = sandbox_path(vm, &path, false, "canvas_image_load")?;
    let result = graphics(vm, "canvas_image_load")?.image_load(&path);
    match result {
        Ok(id) => Ok(Value::Int(id as i64)),
        Err(error) => Err(vm.runtime_error(
            "CTX311",
            format!("canvas_image_load failed: {error}"),
            "فشل تحميل الصورة",
        )),
    }
}

pub fn image_from_base64(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = crate::text_arg(vm, args, 0, "canvas_image_from_base64")?;
    let Some(bytes) = base64_decode(&text) else {
        return Err(type_error(
            vm,
            "canvas_image_from_base64 expects valid base64",
        ));
    };
    let result = graphics(vm, "canvas_image_from_base64")?.image_from_bytes(&bytes);
    match result {
        Ok(id) => Ok(Value::Int(id as i64)),
        Err(error) => Err(vm.runtime_error(
            "CTX311",
            format!("canvas_image_from_base64 failed: {error}"),
            "فشل فك ترميز الصورة",
        )),
    }
}

pub fn image_draw(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let id = image_id(vm, args, 0, "canvas_image_draw")?;
    let x = float_arg(vm, args, 1, "canvas_image_draw")?;
    let y = float_arg(vm, args, 2, "canvas_image_draw")?;
    let ok = graphics(vm, "canvas_image_draw")?.image_draw(id, x, y);
    Ok(Value::Bool(ok))
}

pub fn image_draw_scaled(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let id = image_id(vm, args, 0, "canvas_image_draw_scaled")?;
    let x = float_arg(vm, args, 1, "canvas_image_draw_scaled")?;
    let y = float_arg(vm, args, 2, "canvas_image_draw_scaled")?;
    let w = float_arg(vm, args, 3, "canvas_image_draw_scaled")?;
    let h = float_arg(vm, args, 4, "canvas_image_draw_scaled")?;
    let ok = graphics(vm, "canvas_image_draw_scaled")?.image_draw_scaled(id, x, y, w, h);
    Ok(Value::Bool(ok))
}

pub fn image_width(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let id = image_id(vm, args, 0, "canvas_image_width")?;
    let width = graphics(vm, "canvas_image_width")?
        .image_size(id)
        .map(|(w, _)| w as i64)
        .unwrap_or(0);
    Ok(Value::Int(width))
}

pub fn image_height(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let id = image_id(vm, args, 0, "canvas_image_height")?;
    let height = graphics(vm, "canvas_image_height")?
        .image_size(id)
        .map(|(_, h)| h as i64)
        .unwrap_or(0);
    Ok(Value::Int(height))
}

pub fn image_save(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let id = image_id(vm, args, 0, "canvas_image_save")?;
    let path = crate::text_arg(vm, args, 1, "canvas_image_save")?;
    let ok = graphics(vm, "canvas_image_save")?
        .image_save(id, &path)
        .is_ok();
    Ok(Value::Bool(ok))
}

pub fn image_get(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let id = image_id(vm, args, 0, "canvas_image_get")?;
    let x = int_arg(vm, args, 1, "canvas_image_get")?;
    let y = int_arg(vm, args, 2, "canvas_image_get")?;
    let pixel = vm
        .graphics()
        .and_then(|g| g.image_get(id, x.max(0) as u32, y.max(0) as u32));
    match pixel {
        Some(color) => Ok(color_list(vm, color)),
        None => Ok(Value::Null),
    }
}

pub fn image_set(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let id = image_id(vm, args, 0, "canvas_image_set")?;
    let x = int_arg(vm, args, 1, "canvas_image_set")?;
    let y = int_arg(vm, args, 2, "canvas_image_set")?;
    let color = color(vm, args, 3, "canvas_image_set")?;
    let ok =
        graphics(vm, "canvas_image_set")?.image_set(id, x.max(0) as u32, y.max(0) as u32, color);
    Ok(Value::Bool(ok))
}

pub fn image_resize(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let id = image_id(vm, args, 0, "canvas_image_resize")?;
    let w = int_arg(vm, args, 1, "canvas_image_resize")?;
    let h = int_arg(vm, args, 2, "canvas_image_resize")?;
    if w <= 0 || h <= 0 || w > MAX_SIDE || h > MAX_SIDE {
        return Err(vm.runtime_error(
            "CTX314",
            format!("canvas_image_resize dimensions must be between 1 and {MAX_SIDE}"),
            format!("أبعاد canvas_image_resize يجب أن تكون بين 1 و{MAX_SIDE}"),
        ));
    }
    if (w as usize) * (h as usize) * 4 > MAX_BYTES {
        return Err(vm.runtime_error(
            "CTX314",
            "canvas_image_resize output is too large",
            "ناتج canvas_image_resize كبير جدًا",
        ));
    }
    Ok(image_value(
        graphics(vm, "canvas_image_resize")?.image_resize(id, w as u32, h as u32),
    ))
}

pub fn image_grayscale(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let id = image_id(vm, args, 0, "canvas_image_grayscale")?;
    Ok(image_value(
        graphics(vm, "canvas_image_grayscale")?.image_grayscale(id),
    ))
}

pub fn image_blur(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let id = image_id(vm, args, 0, "canvas_image_blur")?;
    let sigma = float_arg(vm, args, 1, "canvas_image_blur")?.max(0.0);
    if !sigma.is_finite() || sigma > MAX_BLUR_SIGMA {
        return Err(vm.runtime_error(
            "CTX314",
            format!("canvas_image_blur sigma must be between 0 and {MAX_BLUR_SIGMA}"),
            format!("انحراف canvas_image_blur يجب أن يكون بين 0 و{MAX_BLUR_SIGMA}"),
        ));
    }
    Ok(image_value(
        graphics(vm, "canvas_image_blur")?.image_blur(id, sigma),
    ))
}

pub fn image_crop(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let id = image_id(vm, args, 0, "canvas_image_crop")?;
    let x = int_arg(vm, args, 1, "canvas_image_crop")?.max(0) as u32;
    let y = int_arg(vm, args, 2, "canvas_image_crop")?.max(0) as u32;
    let w = int_arg(vm, args, 3, "canvas_image_crop")?.max(1) as u32;
    let h = int_arg(vm, args, 4, "canvas_image_crop")?.max(1) as u32;
    Ok(image_value(
        graphics(vm, "canvas_image_crop")?.image_crop(id, x, y, w, h),
    ))
}

pub fn present(vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    let (pixels, width, height) = {
        let Some(graphics) = vm.graphics() else {
            return Err(type_error(
                vm,
                "canvas_present needs canvas_new(width, height) first",
            ));
        };
        (graphics.pixels(), graphics.width(), graphics.height())
    };
    Ok(Value::Bool(vm.host().present(&pixels, width, height)))
}

pub fn window_open(vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Bool(vm.host().window_open()))
}

pub fn key_down(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let key = crate::text_arg(vm, args, 0, "canvas_key_down")?;
    Ok(Value::Bool(vm.host().key_down(&key)))
}

pub fn key_pressed(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let key = crate::text_arg(vm, args, 0, "canvas_key_pressed")?;
    Ok(Value::Bool(vm.host().key_pressed(&key)))
}

pub fn mouse_x(vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Float(vm.host().mouse_x() as f64))
}

pub fn mouse_y(vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Float(vm.host().mouse_y() as f64))
}

pub fn mouse_down(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let button = int_arg(vm, args, 0, "canvas_mouse_down")?.clamp(0, 2) as u8;
    Ok(Value::Bool(vm.host().mouse_down(button)))
}

pub fn mouse_wheel(vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Float(vm.host().mouse_wheel() as f64))
}

fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut buffer = 0u32;
    let mut bits = 0u32;
    for ch in text.chars() {
        if ch.is_whitespace() || ch == '=' {
            continue;
        }
        let value = match ch {
            'A'..='Z' => ch as u32 - 'A' as u32,
            'a'..='z' => ch as u32 - 'a' as u32 + 26,
            '0'..='9' => ch as u32 - '0' as u32 + 52,
            '+' => 62,
            '/' => 63,
            _ => return None,
        };
        buffer = (buffer << 6) | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buffer >> bits) & 0xFF) as u8);
        }
    }
    Some(out)
}

/// `canvas_save(path)` writes the current surface to an image file.
pub fn save(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let path = crate::text_arg(vm, args, 0, "canvas_save")?;
    let path = sandbox_path(vm, &path, true, "canvas_save")?;
    let ok = graphics(vm, "canvas_save")?.save(&path).is_ok();
    Ok(Value::Bool(ok))
}

fn sandbox_path(vm: &Vm, path: &str, write: bool, name: &str) -> Result<String, RuntimeError> {
    let Some(root) = cortex_vm::sandbox::root() else {
        return Ok(path.to_string());
    };
    let resolved = if write {
        cortex_vm::sandbox::resolve_write(&root, path)
    } else {
        cortex_vm::sandbox::resolve_read(&root, path)
    };
    resolved
        .map(|path| path.display().to_string())
        .map_err(|error| {
            vm.runtime_error(
                "CTX311",
                format!("{name}: {error}"),
                format!("{name}: المسار خارج جذر العزل"),
            )
        })
}

#[cfg(test)]
mod color_tests {
    use super::parse_color_text;

    #[test]
    fn parses_hex_forms_and_names() {
        assert_eq!(parse_color_text("#f00"), Some([255, 0, 0, 255]));
        assert_eq!(parse_color_text("#00ff0080"), Some([0, 255, 0, 128]));
        assert_eq!(parse_color_text("red"), Some([255, 0, 0, 255]));
        assert_eq!(parse_color_text("Transparent"), Some([0, 0, 0, 0]));
    }

    #[test]
    fn rejects_bad_colours() {
        for text in ["", "#", "#ggg", "#12345", "notacolour", "ff0000"] {
            assert_eq!(parse_color_text(text), None, "{text}");
        }
    }
}
