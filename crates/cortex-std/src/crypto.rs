use cortex_vm::{Object, RuntimeError, Value, Vm};
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256, Sha512};

use crate::{text_arg, type_error};

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push(DIGITS[(byte >> 4) as usize] as char);
        output.push(DIGITS[(byte & 0x0f) as usize] as char);
    }
    output
}

fn bytes_arg(vm: &Vm, args: &[Value], index: usize, name: &str) -> Result<Vec<u8>, RuntimeError> {
    let Some(Value::Obj(id)) = args.get(index) else {
        return Err(type_error(vm, &format!("{name} expects a list of bytes")));
    };
    let Object::List(items) = vm.heap_get(*id) else {
        return Err(type_error(vm, &format!("{name} expects a list of bytes")));
    };
    items
        .iter()
        .map(|value| match value {
            Value::Int(byte) => u8::try_from(*byte)
                .map_err(|_| type_error(vm, &format!("{name} expects bytes in 0..=255"))),
            _ => Err(type_error(vm, &format!("{name} expects bytes in 0..=255"))),
        })
        .collect()
}

fn fill_random(vm: &mut Vm, bytes: &mut [u8], name: &str) -> Result<(), RuntimeError> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        if let Err(error) = getrandom::fill(bytes) {
            return Err(vm.runtime_error(
                "CTX311",
                format!("{name} could not read OS randomness: {error}"),
                format!("تعذر على {name} قراءة عشوائية نظام التشغيل: {error}"),
            ));
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        vm.host().random_bytes(bytes).map_err(|error| {
            vm.runtime_error(
                "CTX311",
                format!("{name} could not read browser randomness: {error}"),
                format!("تعذر على {name} قراءة عشوائية المتصفح: {error}"),
            )
        })?;
    }
    Ok(())
}

pub fn sha256(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "sha256")?;
    let digest = Sha256::digest(text.as_bytes());
    Ok(vm.alloc_string(hex(&digest)))
}

pub fn sha512(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "sha512")?;
    let digest = Sha512::digest(text.as_bytes());
    Ok(vm.alloc_string(hex(&digest)))
}

pub fn sha256_bytes(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let bytes = bytes_arg(vm, args, 0, "sha256_bytes")?;
    let digest = Sha256::digest(&bytes);
    Ok(vm.alloc_string(hex(&digest)))
}

pub fn sha512_bytes(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let bytes = bytes_arg(vm, args, 0, "sha512_bytes")?;
    let digest = Sha512::digest(&bytes);
    Ok(vm.alloc_string(hex(&digest)))
}

pub fn hmac_sha256(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let key = text_arg(vm, args, 0, "hmac_sha256")?;
    let message = text_arg(vm, args, 1, "hmac_sha256")?;
    let mut mac = Hmac::<Sha256>::new_from_slice(key.as_bytes()).map_err(|_| {
        vm.runtime_error(
            "CTX302",
            "hmac_sha256 key is invalid",
            "مفتاح hmac_sha256 غير صالح",
        )
    })?;
    mac.update(message.as_bytes());
    Ok(vm.alloc_string(hex(&mac.finalize().into_bytes())))
}

pub fn pbkdf2_sha256(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let password = text_arg(vm, args, 0, "pbkdf2_sha256")?;
    let salt = text_arg(vm, args, 1, "pbkdf2_sha256")?;
    let iterations = match args.get(2) {
        Some(Value::Int(value)) if (1..=1_000_000).contains(value) => *value as u32,
        Some(Value::Int(_)) => {
            return Err(vm.runtime_error(
                "CTX302",
                "pbkdf2_sha256 iterations must be between 1 and 1000000",
                "عدد تكرارات pbkdf2_sha256 يجب أن يكون بين 1 و1000000",
            ));
        }
        _ => {
            return Err(type_error(
                vm,
                "pbkdf2_sha256 expects an integer iteration count",
            ));
        }
    };
    let length = match args.get(3) {
        Some(Value::Int(value)) if (1..=64).contains(value) => *value as usize,
        Some(Value::Int(_)) => {
            return Err(vm.runtime_error(
                "CTX302",
                "pbkdf2_sha256 length must be between 1 and 64",
                "طول pbkdf2_sha256 يجب أن يكون بين 1 و64",
            ));
        }
        _ => return Err(type_error(vm, "pbkdf2_sha256 expects an output length")),
    };
    let salt = decode_hex(vm, &salt, "pbkdf2_sha256")?;
    let mut output = Vec::with_capacity(length);
    let mut block = 1u32;
    while output.len() < length {
        let mut mac = Hmac::<Sha256>::new_from_slice(password.as_bytes()).map_err(|_| {
            vm.runtime_error(
                "CTX302",
                "pbkdf2_sha256 key is invalid",
                "مفتاح pbkdf2_sha256 غير صالح",
            )
        })?;
        mac.update(&salt);
        mac.update(&block.to_be_bytes());
        let mut u: [u8; 32] = mac.finalize().into_bytes().into();
        let mut t = u;
        for _ in 1..iterations {
            let mut mac = Hmac::<Sha256>::new_from_slice(password.as_bytes()).map_err(|_| {
                vm.runtime_error(
                    "CTX302",
                    "pbkdf2_sha256 key is invalid",
                    "مفتاح pbkdf2_sha256 غير صالح",
                )
            })?;
            mac.update(&u);
            u = mac.finalize().into_bytes().into();
            for (left, right) in t.iter_mut().zip(u.iter()) {
                *left ^= *right;
            }
        }
        output.extend_from_slice(&t);
        block += 1;
    }
    output.truncate(length);
    Ok(vm.alloc_string(hex(&output)))
}

fn decode_hex(vm: &Vm, text: &str, name: &str) -> Result<Vec<u8>, RuntimeError> {
    let text = text.trim();
    let chars: Vec<char> = text.chars().collect();
    if !chars.len().is_multiple_of(2) {
        return Err(type_error(
            vm,
            &format!("{name} expects an even number of hex digits"),
        ));
    }
    let mut bytes = Vec::with_capacity(chars.len() / 2);
    for pair in chars.chunks(2) {
        let high = pair[0].to_digit(16);
        let low = pair[1].to_digit(16);
        match (high, low) {
            (Some(high), Some(low)) => bytes.push((high * 16 + low) as u8),
            _ => {
                return Err(type_error(
                    vm,
                    &format!("{name} found an invalid hex digit"),
                ));
            }
        }
    }
    Ok(bytes)
}

pub fn secure_compare(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let left = text_arg(vm, args, 0, "secure_compare")?;
    let right = text_arg(vm, args, 1, "secure_compare")?;
    let (left, right) = (left.as_bytes(), right.as_bytes());
    let mut difference = left.len() ^ right.len();
    let length = left.len().max(right.len());
    for index in 0..length {
        let a = left.get(index).copied().unwrap_or(0);
        let b = right.get(index).copied().unwrap_or(0);
        difference |= usize::from(a ^ b);
    }
    Ok(Value::Bool(difference == 0))
}

pub fn random_bytes(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let count = match args.first() {
        Some(Value::Int(value)) if (0..=1_000_000).contains(value) => *value as usize,
        Some(Value::Int(_)) => {
            return Err(vm.runtime_error(
                "CTX302",
                "random_bytes length must be between 0 and 1000000",
                "طول random_bytes يجب أن يكون بين 0 و1000000",
            ));
        }
        _ => return Err(type_error(vm, "random_bytes expects an integer")),
    };
    let mut bytes = vec![0u8; count];
    fill_random(vm, &mut bytes, "random_bytes")?;
    Ok(vm.alloc_object_value(Object::List(
        bytes
            .into_iter()
            .map(|byte| Value::Int(byte as i64))
            .collect(),
    )))
}

pub fn uuid(vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    let mut bytes = [0u8; 16];
    fill_random(vm, &mut bytes, "uuid")?;
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let text = format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        bytes[0],
        bytes[1],
        bytes[2],
        bytes[3],
        bytes[4],
        bytes[5],
        bytes[6],
        bytes[7],
        bytes[8],
        bytes[9],
        bytes[10],
        bytes[11],
        bytes[12],
        bytes[13],
        bytes[14],
        bytes[15]
    );
    Ok(vm.alloc_string(text))
}
