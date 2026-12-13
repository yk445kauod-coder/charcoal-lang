use charcoal_vm::{Canvas, Object, RuntimeError, Value, Vm};

use crate::type_error;

const MAX_SIDE: i64 = 4096;
const MAX_BYTES: usize = 64 * 1024 * 1024;

fn int_arg(vm: &Vm, args: &[Value], index: usize, name: &str) -> Result<i64, RuntimeError> {
    match args.get(index) {
        Some(Value::Int(value)) => Ok(*value),
        Some(Value::Float(value)) if value.fract() == 0.0 => Ok(*value as i64),
        _ => Err(type_error(vm, &format!("{name} expects an integer"))),
    }
}

fn color(vm: &Vm, args: &[Value], start: usize, name: &str) -> Result<[u8; 4], RuntimeError> {
    Ok([
        int_arg(vm, args, start, name)?.clamp(0, 255) as u8,
        int_arg(vm, args, start + 1, name)?.clamp(0, 255) as u8,
        int_arg(vm, args, start + 2, name)?.clamp(0, 255) as u8,
        int_arg(vm, args, start + 3, name)?.clamp(0, 255) as u8,
    ])
}

fn require_canvas<'a>(vm: &'a mut Vm, name: &str) -> Result<&'a mut Canvas, RuntimeError> {
    if vm.canvas().is_none() {
        return Err(type_error(
            vm,
            &format!("{name} needs canvas_new(width, height) first"),
        ));
    }
    Ok(vm.canvas_mut().expect("canvas was checked"))
}

pub fn new_canvas(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let width = int_arg(vm, args, 0, "canvas_new")?;
    let height = int_arg(vm, args, 1, "canvas_new")?;
    if width <= 0 || height <= 0 || width > MAX_SIDE || height > MAX_SIDE {
        return Err(vm.runtime_error(
            "CHC301",
            format!("canvas size must be between 1 and {MAX_SIDE}"),
            "حجم اللوحة غير صالح",
        ));
    }
    if (width as usize) * (height as usize) * 4 > MAX_BYTES {
        return Err(vm.runtime_error("CHC301", "canvas is too large", "اللوحة كبيرة جدًا"));
    }
    vm.canvas_new(width as u32, height as u32);
    Ok(Value::Null)
}

pub fn width(vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Int(
        vm.canvas().map(|canvas| canvas.width as i64).unwrap_or(0),
    ))
}

pub fn height(vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Int(
        vm.canvas().map(|canvas| canvas.height as i64).unwrap_or(0),
    ))
}

pub fn clear(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let fill = color(vm, args, 0, "canvas_clear")?;
    let canvas = require_canvas(vm, "canvas_clear")?;
    for pixel in canvas.pixels.chunks_exact_mut(4) {
        pixel.copy_from_slice(&fill);
    }
    Ok(Value::Null)
}

pub fn pixel(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let x = int_arg(vm, args, 0, "canvas_pixel")?;
    let y = int_arg(vm, args, 1, "canvas_pixel")?;
    let fill = color(vm, args, 2, "canvas_pixel")?;
    require_canvas(vm, "canvas_pixel")?.set(x, y, fill);
    Ok(Value::Null)
}

pub fn get(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let x = int_arg(vm, args, 0, "canvas_get")?;
    let y = int_arg(vm, args, 1, "canvas_get")?;
    let pixel = vm.canvas().and_then(|canvas| canvas.get(x, y));
    match pixel {
        Some([r, g, b, a]) => Ok(vm.alloc_object_value(Object::List(vec![
            Value::Int(r as i64),
            Value::Int(g as i64),
            Value::Int(b as i64),
            Value::Int(a as i64),
        ]))),
        None => Ok(Value::Null),
    }
}

pub fn line(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let x1 = int_arg(vm, args, 0, "canvas_line")?;
    let y1 = int_arg(vm, args, 1, "canvas_line")?;
    let x2 = int_arg(vm, args, 2, "canvas_line")?;
    let y2 = int_arg(vm, args, 3, "canvas_line")?;
    let fill = color(vm, args, 4, "canvas_line")?;
    let canvas = require_canvas(vm, "canvas_line")?;
    let dx = (x2 - x1).abs();
    let dy = -(y2 - y1).abs();
    let sx = if x1 < x2 { 1 } else { -1 };
    let sy = if y1 < y2 { 1 } else { -1 };
    let mut error = dx + dy;
    let (mut x, mut y) = (x1, y1);
    loop {
        canvas.set(x, y, fill);
        if x == x2 && y == y2 {
            break;
        }
        let doubled = 2 * error;
        if doubled >= dy {
            error += dy;
            x += sx;
        }
        if doubled <= dx {
            error += dx;
            y += sy;
        }
    }
    Ok(Value::Null)
}

pub fn rect(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let x = int_arg(vm, args, 0, "canvas_rect")?;
    let y = int_arg(vm, args, 1, "canvas_rect")?;
    let width = int_arg(vm, args, 2, "canvas_rect")?.max(0);
    let height = int_arg(vm, args, 3, "canvas_rect")?.max(0);
    let fill = color(vm, args, 4, "canvas_rect")?;
    let canvas = require_canvas(vm, "canvas_rect")?;
    if width == 0 || height == 0 {
        return Ok(Value::Null);
    }
    for offset in 0..width {
        canvas.set(x + offset, y, fill);
        canvas.set(x + offset, y + height - 1, fill);
    }
    for offset in 0..height {
        canvas.set(x, y + offset, fill);
        canvas.set(x + width - 1, y + offset, fill);
    }
    Ok(Value::Null)
}

pub fn fill_rect(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let x = int_arg(vm, args, 0, "canvas_fill_rect")?;
    let y = int_arg(vm, args, 1, "canvas_fill_rect")?;
    let width = int_arg(vm, args, 2, "canvas_fill_rect")?.max(0);
    let height = int_arg(vm, args, 3, "canvas_fill_rect")?.max(0);
    let fill = color(vm, args, 4, "canvas_fill_rect")?;
    let canvas = require_canvas(vm, "canvas_fill_rect")?;
    for row in 0..height {
        for column in 0..width {
            canvas.set(x + column, y + row, fill);
        }
    }
    Ok(Value::Null)
}

pub fn circle(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let cx = int_arg(vm, args, 0, "canvas_circle")?;
    let cy = int_arg(vm, args, 1, "canvas_circle")?;
    let radius = int_arg(vm, args, 2, "canvas_circle")?.max(0);
    let fill = color(vm, args, 3, "canvas_circle")?;
    let canvas = require_canvas(vm, "canvas_circle")?;
    let mut x = radius;
    let mut y = 0;
    let mut error = 1 - x;
    while x >= y {
        for (dx, dy) in [
            (x, y),
            (y, x),
            (-x, y),
            (y, -x),
            (x, -y),
            (-y, x),
            (-x, -y),
            (-y, -x),
        ] {
            canvas.set(cx + dx, cy + dy, fill);
        }
        y += 1;
        if error < 0 {
            error += 2 * y + 1;
        } else {
            x -= 1;
            error += 2 * (y - x) + 1;
        }
    }
    Ok(Value::Null)
}
