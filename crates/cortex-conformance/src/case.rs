use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub enum CaseError {
    Io(io::Error),
    Missing(&'static str),
    BadExit(String),
}

impl std::fmt::Display for CaseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CaseError::Io(err) => write!(f, "io error: {err}"),
            CaseError::Missing(name) => write!(f, "missing case file: {name}"),
            CaseError::BadExit(value) => write!(f, "invalid exit.txt: {value:?}"),
        }
    }
}

impl std::error::Error for CaseError {}

impl From<io::Error> for CaseError {
    fn from(value: io::Error) -> Self {
        CaseError::Io(value)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Case {
    pub name: String,
    pub source: String,
    pub stdout: String,
    pub stderr: String,
    pub exit_code: i32,
}

pub fn load_cases(root: &Path) -> Result<Vec<Case>, CaseError> {
    let mut cases = Vec::new();
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        cases.push(load_case(&entry.path())?);
    }
    cases.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(cases)
}

fn load_case(dir: &Path) -> Result<Case, CaseError> {
    let name = dir
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or(CaseError::Missing("case name"))?
        .to_string();
    let source = read_required(dir, "main.cortex")?;
    let stdout = read_required(dir, "stdout.txt")?;
    let stderr = read_required(dir, "stderr.txt")?;
    let exit = read_required(dir, "exit.txt")?;
    let exit_code = exit
        .trim()
        .parse::<i32>()
        .map_err(|_| CaseError::BadExit(exit.clone()))?;
    Ok(Case {
        name,
        source,
        stdout,
        stderr,
        exit_code,
    })
}

fn read_required(dir: &Path, file: &'static str) -> Result<String, CaseError> {
    let path = PathBuf::from(dir).join(file);
    fs::read_to_string(path)
        .map(|text| text.replace("\r\n", "\n"))
        .map_err(|err| match err.kind() {
            io::ErrorKind::NotFound => CaseError::Missing(file),
            _ => CaseError::Io(err),
        })
}
