use std::fs;
use std::io;
use std::path::Path;

pub const BUNDLE_MAGIC: &[u8; 16] = b"CHARCOALBUNDLE\0\0";

pub fn append_bundle(launcher: &Path, bytecode: &[u8], output: &Path) -> io::Result<()> {
    let mut bytes = fs::read(launcher)?;
    bytes.extend_from_slice(bytecode);
    bytes.extend_from_slice(&(bytecode.len() as u64).to_le_bytes());
    bytes.extend_from_slice(BUNDLE_MAGIC);
    fs::write(output, bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(output, fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}

pub fn read_bundle(executable: &Path) -> io::Result<Option<Vec<u8>>> {
    let bytes = fs::read(executable)?;
    if bytes.len() < 24 {
        return Ok(None);
    }
    let magic_start = bytes.len() - BUNDLE_MAGIC.len();
    if &bytes[magic_start..] != BUNDLE_MAGIC {
        return Ok(None);
    }
    let length_start = magic_start - 8;
    let length = u64::from_le_bytes(
        bytes[length_start..magic_start]
            .try_into()
            .expect("eight bytes"),
    ) as usize;
    let start = length_start
        .checked_sub(length)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "bundle length is invalid"))?;
    Ok(Some(bytes[start..length_start].to_vec()))
}

pub fn run_bundle_if_present() -> Option<i32> {
    let executable = std::env::current_exe().ok()?;
    let bytes = match read_bundle(&executable) {
        Ok(Some(bytes)) => bytes,
        Ok(None) => return None,
        Err(error) => {
            eprintln!("{error}");
            return Some(1);
        }
    };
    let module = match charcoal_bytecode::deserialize(&bytes) {
        Ok(module) => module,
        Err(diagnostics) => {
            print_bundle_diagnostics(&diagnostics);
            return Some(1);
        }
    };
    match charcoal_runtime::run_module(module) {
        Ok(result) => {
            print!("{}", result.output);
            Some(0)
        }
        Err(diagnostics) => {
            print_bundle_diagnostics(&diagnostics);
            Some(1)
        }
    }
}

fn print_bundle_diagnostics(diagnostics: &[charcoal_syntax::Diagnostic]) {
    for diagnostic in diagnostics {
        eprintln!(
            "{}: {} / {}",
            diagnostic.code, diagnostic.message_en, diagnostic.message_ar
        );
        if let Some(hint) = &diagnostic.hint {
            eprintln!("  hint: {hint}");
        }
    }
}
