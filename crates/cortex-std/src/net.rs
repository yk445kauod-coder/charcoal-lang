//! Blocking TCP client sockets.

use std::io::{Read, Write};
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
use std::time::Duration;

use cortex_vm::{NativeValue, Object, RuntimeError, Value, Vm};

use crate::{text_arg, type_error};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_RECV_BYTES: usize = 16 * 1024 * 1024;

fn send_timeout(vm: &Vm) -> RuntimeError {
    if vm.deadline_expired() {
        vm.timeout_error()
    } else {
        vm.runtime_error("CTX302", "tcp_send timed out", "انتهت مهلة إرسال TCP")
    }
}

fn int_arg(vm: &Vm, args: &[Value], index: usize, name: &str) -> Result<i64, RuntimeError> {
    match args.get(index) {
        Some(Value::Int(value)) => Ok(*value),
        _ => Err(type_error(vm, &format!("{name} expects an integer"))),
    }
}

fn string(vm: &mut Vm, text: impl Into<String>) -> Value {
    vm.alloc_string(text.into())
}

fn stream_arg<'a>(
    vm: &'a Vm,
    args: &'a [Value],
    index: usize,
    name: &str,
) -> Result<&'a TcpStream, RuntimeError> {
    let Some(Value::Obj(id)) = args.get(index) else {
        return Err(type_error(vm, &format!("{name} expects a socket")));
    };
    match vm.heap_get(*id) {
        Object::Native(native) => native
            .downcast_ref::<TcpStream>()
            .ok_or_else(|| type_error(vm, &format!("{name} expects a socket"))),
        _ => Err(type_error(vm, &format!("{name} expects a socket"))),
    }
}

/// `tcp_connect(host, port)` opens a blocking TCP connection.
pub fn connect(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    if cortex_vm::sandbox::root().is_some() {
        return Err(vm.runtime_error(
            "CTX311",
            "tcp_connect is disabled by --sandbox",
            "tcp_connect معطّل داخل العزل",
        ));
    }
    let host = text_arg(vm, args, 0, "tcp_connect")?;
    let port = int_arg(vm, args, 1, "tcp_connect")?;
    if !(0..=65535).contains(&port) {
        return Err(type_error(
            vm,
            "tcp_connect port must be between 0 and 65535",
        ));
    }
    let address = (host.as_str(), port as u16)
        .to_socket_addrs()
        .map_err(|error| {
            vm.runtime_error(
                "CTX302",
                format!("tcp_connect could not resolve {host}: {error}"),
                "تعذر فتح اتصال TCP",
            )
        })?
        .next()
        .ok_or_else(|| {
            vm.runtime_error(
                "CTX302",
                format!("tcp_connect could not resolve {host}"),
                "تعذر فتح اتصال TCP",
            )
        })?;
    let timeout = crate::clamp_timeout(vm, CONNECT_TIMEOUT);
    let stream = TcpStream::connect_timeout(&address, timeout).map_err(|error| {
        if vm.deadline_expired() {
            vm.timeout_error()
        } else {
            vm.runtime_error(
                "CTX302",
                format!("tcp_connect could not connect to {host}:{port}: {error}"),
                "تعذر فتح اتصال TCP",
            )
        }
    })?;
    stream.set_read_timeout(Some(timeout)).map_err(|error| {
        vm.runtime_error(
            "CTX302",
            format!("tcp_connect could not set the read timeout: {error}"),
            "تعذر فتح اتصال TCP",
        )
    })?;
    stream.set_write_timeout(Some(timeout)).map_err(|error| {
        vm.runtime_error(
            "CTX302",
            format!("tcp_connect could not set the write timeout: {error}"),
            "تعذر فتح اتصال TCP",
        )
    })?;
    Ok(vm.alloc_object_value(Object::Native(NativeValue::new("tcp", stream))))
}

/// `tcp_send(socket, text)` writes the whole string and returns the byte count.
pub fn send(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 1, "tcp_send")?;
    let mut stream = stream_arg(vm, args, 0, "tcp_send")?
        .try_clone()
        .map_err(|error| {
            vm.runtime_error(
                "CTX302",
                format!("tcp_send could not clone the socket: {error}"),
                "فشل إرسال TCP",
            )
        })?;
    let bytes = text.as_bytes();
    let budget = crate::clamp_timeout(vm, CONNECT_TIMEOUT);
    let started = std::time::Instant::now();
    let mut written = 0;
    while written < bytes.len() {
        let remaining = budget.saturating_sub(started.elapsed());
        if remaining.is_zero() {
            return Err(send_timeout(vm));
        }
        stream.set_write_timeout(Some(remaining)).map_err(|error| {
            vm.runtime_error(
                "CTX302",
                format!("tcp_send could not set the write timeout: {error}"),
                "فشل إرسال TCP",
            )
        })?;
        match stream.write(&bytes[written..]) {
            Ok(0) => {
                return Err(vm.runtime_error(
                    "CTX302",
                    "tcp_send could not write to the socket",
                    "فشل إرسال TCP",
                ));
            }
            Ok(count) => written += count,
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) && started.elapsed() >= budget =>
            {
                return Err(send_timeout(vm));
            }
            Err(error) => {
                return Err(vm.runtime_error(
                    "CTX302",
                    format!("tcp_send failed: {error}"),
                    "فشل إرسال TCP",
                ));
            }
        }
    }
    Ok(Value::Int(text.len() as i64))
}

/// `tcp_recv(socket[, max_bytes])` reads one chunk and returns it as a string.
/// An empty string means the peer closed the connection.
pub fn recv(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let limit = match args.get(1) {
        Some(Value::Null) | None => 4096,
        Some(_) => {
            let value = int_arg(vm, args, 1, "tcp_recv")?;
            if value < 1 || value as usize > MAX_RECV_BYTES {
                return Err(type_error(
                    vm,
                    "tcp_recv max_bytes must be between 1 and 16777216",
                ));
            }
            value as usize
        }
    };
    let mut stream = stream_arg(vm, args, 0, "tcp_recv")?
        .try_clone()
        .map_err(|error| {
            vm.runtime_error(
                "CTX302",
                format!("tcp_recv could not clone the socket: {error}"),
                "فشل استقبال TCP",
            )
        })?;
    let _ = stream.set_read_timeout(Some(crate::clamp_timeout(vm, CONNECT_TIMEOUT)));
    let mut buffer = vec![0u8; limit];
    let count = stream.read(&mut buffer).map_err(|error| {
        if vm.deadline_expired() {
            vm.timeout_error()
        } else {
            vm.runtime_error(
                "CTX302",
                format!("tcp_recv failed: {error}"),
                "فشل استقبال TCP",
            )
        }
    })?;
    Ok(string(
        vm,
        String::from_utf8_lossy(&buffer[..count]).into_owned(),
    ))
}

/// `tcp_close(socket)` shuts the connection down in both directions.
pub fn close(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let stream = stream_arg(vm, args, 0, "tcp_close")?;
    match stream.shutdown(Shutdown::Both) {
        // macOS reports ENOTCONN when the peer closed first; the connection is
        // already down, which is what the caller asked for.
        Err(error) if error.kind() == std::io::ErrorKind::NotConnected => Ok(Value::Null),
        Err(error) => Err(vm.runtime_error(
            "CTX302",
            format!("tcp_close failed: {error}"),
            "فشل إغلاق TCP",
        )),
        Ok(()) => Ok(Value::Null),
    }
}
