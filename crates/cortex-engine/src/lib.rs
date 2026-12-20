#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

use cortex_pkg::{MANIFEST_FILE, Manifest, ManifestError, find_root};
use cortex_runtime::{
    RunOptions, RunResult, check_source, run_source_capture, run_source_stdin_with,
};
use cortex_syntax::Diagnostic;

#[derive(Debug)]
pub struct Project {
    root: PathBuf,
    manifest: Manifest,
}

impl Project {
    pub fn open(start: &Path) -> Result<Self, ProjectError> {
        let start = start.canonicalize().unwrap_or_else(|_| start.to_path_buf());
        let root = find_root(&start).ok_or_else(|| ProjectError::MissingManifest {
            path: start.clone(),
        })?;
        let root = root.canonicalize().unwrap_or(root);
        let manifest_path = root.join(MANIFEST_FILE);
        if !inside_root(&root, &manifest_path) {
            return Err(ProjectError::UnsafePath(manifest_path));
        }
        let manifest = Manifest::load(&root)?;
        Ok(Self { root, manifest })
    }

    pub fn create(root: &Path, name: &str) -> Result<Self, ProjectError> {
        let manifest_path = root.join(MANIFEST_FILE);
        if manifest_path.exists() {
            return Err(ProjectError::AlreadyExists(manifest_path));
        }
        fs::create_dir_all(root)?;
        let manifest = Manifest::new(name);
        fs::write(&manifest_path, manifest.to_toml()?)?;
        fs::write(manifest.entry_path(root), "show \"Hello, Cortex!\"\n")?;
        Ok(Self {
            root: root.to_path_buf(),
            manifest,
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    pub fn manifest_text(&self) -> Result<String, ProjectError> {
        let path = self.root.join(MANIFEST_FILE);
        if fs::symlink_metadata(&path).is_ok() && !inside_root(&self.root, &path) {
            return Err(ProjectError::UnsafePath(path));
        }
        Ok(fs::read_to_string(path)?)
    }

    pub fn save_manifest_text(&mut self, text: &str) -> Result<(), ProjectError> {
        let manifest = Manifest::parse(text)?;
        fs::write(self.root.join(MANIFEST_FILE), text)?;
        self.manifest = manifest;
        Ok(())
    }

    pub fn dependencies(&self) -> &BTreeMap<String, String> {
        &self.manifest.dependencies
    }

    pub fn install(&mut self, name: &str, version: &str) -> Result<(), ProjectError> {
        self.manifest.install(name, version);
        self.write_manifest()
    }

    pub fn remove(&mut self, name: &str) -> Result<bool, ProjectError> {
        let removed = self.manifest.remove(name);
        if removed {
            self.write_manifest()?;
        }
        Ok(removed)
    }

    pub fn entry_path(&self) -> PathBuf {
        self.manifest.entry_path(&self.root)
    }

    pub fn source(&self) -> Result<String, ProjectError> {
        let path = self.entry_path();
        if fs::symlink_metadata(&path).is_ok() && !inside_root(&self.root, &path) {
            return Err(ProjectError::UnsafePath(path));
        }
        Ok(fs::read_to_string(path)?)
    }

    pub fn check(&self) -> Result<Vec<LocatedDiagnostic>, ProjectError> {
        let source = self.source()?;
        self.check_source(&source, &self.entry_path().display().to_string())
    }

    pub fn run(&self) -> Result<RunResult, RunFailureOrProjectError> {
        let source = self.source().map_err(RunFailureOrProjectError::Project)?;
        self.run_source(&source, &self.entry_path().display().to_string())
    }

    pub fn check_source(
        &self,
        source: &str,
        name: &str,
    ) -> Result<Vec<LocatedDiagnostic>, ProjectError> {
        let expanded = self.expand_source(source, name)?;
        let result = check_source(&expanded.source, name);
        Ok(result
            .diagnostics
            .iter()
            .map(|diagnostic| locate(&expanded, diagnostic))
            .collect())
    }

    pub fn run_source(
        &self,
        source: &str,
        name: &str,
    ) -> Result<RunResult, RunFailureOrProjectError> {
        let expanded = self
            .expand_source(source, name)
            .map_err(RunFailureOrProjectError::Project)?;
        match run_source_capture(&expanded.source, name) {
            Ok(result) => Ok(result),
            Err(failure) => Err(RunFailureOrProjectError::Run(ProjectRunFailure {
                output: failure.output,
                diagnostics: failure
                    .diagnostics
                    .iter()
                    .map(|diagnostic| locate(&expanded, diagnostic))
                    .collect(),
            })),
        }
    }

    pub fn run_source_stdin(
        &self,
        source: &str,
        name: &str,
    ) -> Result<RunResult, RunFailureOrProjectError> {
        self.run_source_stdin_with(source, name, RunOptions::default())
    }

    pub fn run_source_stdin_with(
        &self,
        source: &str,
        name: &str,
        options: RunOptions,
    ) -> Result<RunResult, RunFailureOrProjectError> {
        let expanded = self
            .expand_source(source, name)
            .map_err(RunFailureOrProjectError::Project)?;
        match run_source_stdin_with(&expanded.source, name, options) {
            Ok(result) => Ok(result),
            Err(failure) => Err(RunFailureOrProjectError::Run(ProjectRunFailure {
                output: failure.output,
                diagnostics: failure
                    .diagnostics
                    .iter()
                    .map(|diagnostic| locate(&expanded, diagnostic))
                    .collect(),
            })),
        }
    }

    pub fn run_source_function_with(
        &self,
        source: &str,
        name: &str,
        function: &str,
        options: RunOptions,
    ) -> Result<RunResult, RunFailureOrProjectError> {
        let expanded = self
            .expand_source(source, name)
            .map_err(RunFailureOrProjectError::Project)?;
        match cortex_runtime::run_source_stdin_function_with(
            &expanded.source,
            name,
            function,
            options,
        ) {
            Ok(result) => Ok(result),
            Err(failure) => Err(RunFailureOrProjectError::Run(ProjectRunFailure {
                output: failure.output,
                diagnostics: failure
                    .diagnostics
                    .iter()
                    .map(|diagnostic| locate(&expanded, diagnostic))
                    .collect(),
            })),
        }
    }

    pub fn run_source_with_host(
        &self,
        source: &str,
        name: &str,
        host: Box<dyn cortex_runtime::HostTrait>,
        options: RunOptions,
    ) -> Result<RunResult, RunFailureOrProjectError> {
        let expanded = self
            .expand_source(source, name)
            .map_err(RunFailureOrProjectError::Project)?;
        match cortex_runtime::run_source_with_host(&expanded.source, name, host, options) {
            Ok(result) => Ok(result),
            Err(failure) => Err(RunFailureOrProjectError::Run(ProjectRunFailure {
                output: failure.output,
                diagnostics: failure
                    .diagnostics
                    .iter()
                    .map(|diagnostic| locate(&expanded, diagnostic))
                    .collect(),
            })),
        }
    }

    pub fn expand_source(&self, source: &str, name: &str) -> Result<ExpandedSource, ProjectError> {
        let mut context = ExpandContext {
            root: &self.root,
            visited: BTreeSet::new(),
            output: String::new(),
            segments: Vec::new(),
            next_line: 1,
        };
        if let Ok(canonical) =
            fs::canonicalize(Path::new(name)).or_else(|_| fs::canonicalize(self.root.join(name)))
        {
            context.visited.insert(canonical);
        }
        let label = relative_label(&self.root, Path::new(name));
        let base = Path::new(name)
            .parent()
            .map(|parent| self.root.join(parent))
            .unwrap_or_else(|| self.root.clone());
        context.expand_text(source, &label, &base, 0, false)?;
        Ok(ExpandedSource {
            source: context.output,
            segments: context.segments,
        })
    }

    pub fn tests(&self) -> Result<Vec<PathBuf>, ProjectError> {
        let tests = self.root.join("tests");
        if !tests.is_dir() {
            return Ok(Vec::new());
        }
        let mut files = Vec::new();
        collect_coal_files(&tests, &mut files)?;
        files.sort();
        Ok(files)
    }

    pub fn relative(&self, path: &Path) -> PathBuf {
        path.strip_prefix(&self.root).unwrap_or(path).to_path_buf()
    }

    fn write_manifest(&self) -> Result<(), ProjectError> {
        fs::write(self.root.join(MANIFEST_FILE), self.manifest.to_toml()?)?;
        Ok(())
    }
}

/// Expands leading `use` lines relative to a single file, without a manifest.
pub fn expand_standalone_source(source: &str, path: &Path) -> Result<ExpandedSource, ProjectError> {
    let base = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let root = base
        .ancestors()
        .find(|directory| {
            directory.join("cortex.toml").is_file() || directory.join("charcoal.toml").is_file()
        })
        .map(|directory| fs::canonicalize(directory).unwrap_or_else(|_| directory.to_path_buf()))
        .unwrap_or_else(|| fs::canonicalize(base).unwrap_or_else(|_| base.to_path_buf()));
    let mut context = ExpandContext {
        root: &root,
        visited: BTreeSet::new(),
        output: String::new(),
        segments: Vec::new(),
        next_line: 1,
    };
    if let Ok(canonical) = fs::canonicalize(path) {
        context.visited.insert(canonical);
    }
    let label = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    context.expand_text(source, &label, &root, 0, false)?;
    Ok(ExpandedSource {
        source: context.output,
        segments: context.segments,
    })
}

/// Maps diagnostics from expanded source back to their original files.
pub fn locate_diagnostics(
    expanded: &ExpandedSource,
    diagnostics: &[Diagnostic],
) -> Vec<LocatedDiagnostic> {
    diagnostics
        .iter()
        .map(|diagnostic| locate(expanded, diagnostic))
        .collect()
}

struct ExpandContext<'a> {
    root: &'a Path,
    visited: BTreeSet<PathBuf>,
    output: String,
    segments: Vec<SourceSegment>,
    next_line: u32,
}

impl ExpandContext<'_> {
    fn expand_file(&mut self, path: &Path, depth: usize) -> Result<(), ProjectError> {
        if depth > 16 {
            return Err(ProjectError::ImportDepth(path.to_path_buf()));
        }
        let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        if !self.visited.insert(canonical.clone()) {
            return Ok(());
        }
        let source = fs::read_to_string(&canonical)?;
        let label = relative_label(self.root, &canonical);
        let base = canonical.parent().unwrap_or(self.root);
        self.expand_text(&source, &label, base, depth + 1, true)
    }

    fn expand_text(
        &mut self,
        source: &str,
        label: &str,
        base: &Path,
        depth: usize,
        terminate: bool,
    ) -> Result<(), ProjectError> {
        let mut lines = source.lines().peekable();
        let mut imports = Vec::new();
        let mut leading = Vec::new();
        while let Some(line) = lines.peek() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                leading.push((*line).to_string());
                lines.next();
                continue;
            }
            let Some(name) = trimmed.strip_prefix("use ") else {
                break;
            };
            let name = name.trim().trim_end_matches(';').trim();
            if name.is_empty() {
                return Err(ProjectError::InvalidImport {
                    file: label.to_string(),
                    line: trimmed.to_string(),
                });
            }
            imports.push(name.to_string());
            leading.push(String::new());
            lines.next();
        }

        for import in imports {
            let path =
                self.resolve_import(&import, base)
                    .ok_or_else(|| ProjectError::MissingModule {
                        name: import.clone(),
                        from: label.to_string(),
                    })?;
            self.expand_file(&path, depth)?;
        }

        leading.extend(lines.map(str::to_string));
        let remaining = leading.join("\n");
        if !remaining.trim().is_empty() {
            self.append_segment(label, &remaining, terminate);
        }
        Ok(())
    }

    fn append_segment(&mut self, label: &str, source: &str, terminate: bool) {
        if !self.output.is_empty() {
            self.output.push('\n');
            self.next_line += 1;
        }
        let start_line = self.next_line;
        let mut source = source.to_string();
        if terminate {
            if source.ends_with('\n') {
                source.insert(source.len() - 1, ';');
            } else {
                source.push(';');
            }
        }
        self.output.push_str(&source);
        if !source.ends_with('\n') {
            self.output.push('\n');
        }
        let line_count = source.lines().count().max(1) as u32;
        self.segments.push(SourceSegment {
            file: label.to_string(),
            start_line,
            line_count,
        });
        self.next_line += line_count;
    }

    fn resolve_import(&self, name: &str, base: &Path) -> Option<PathBuf> {
        if name.is_empty()
            || !name
                .chars()
                .all(|character| character.is_alphanumeric() || "._/-".contains(character))
        {
            return None;
        }
        let relative = name.replace('.', "/");
        let relative_path = Path::new(&relative);
        if relative_path.is_absolute()
            || relative_path.components().any(|component| {
                matches!(
                    component,
                    Component::ParentDir | Component::RootDir | Component::Prefix(_)
                )
            })
        {
            return None;
        }
        let mut candidates = vec![
            base.join(format!("{relative}.cortex")),
            self.root
                .join("packages")
                .join(format!("{relative}.cortex")),
            self.root
                .join("packages")
                .join(&relative)
                .join("main.cortex"),
            self.root.join("plugins").join(format!("{relative}.cortex")),
            self.root
                .join("plugins")
                .join(&relative)
                .join("main.cortex"),
            self.root.join("src").join(format!("{relative}.cortex")),
            self.root.join(format!("{relative}.cortex")),
        ];
        candidates.dedup();
        candidates
            .into_iter()
            .find(|path| path.is_file() && self.inside_root(path))
    }

    fn inside_root(&self, path: &Path) -> bool {
        inside_root(self.root, path)
    }
}

fn inside_root(root: &Path, path: &Path) -> bool {
    let Ok(root) = fs::canonicalize(root) else {
        return false;
    };
    let Ok(path) = fs::canonicalize(path) else {
        return false;
    };
    path.starts_with(root)
}

fn relative_label(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

#[derive(Clone, Debug)]
pub struct SourceSegment {
    pub file: String,
    pub start_line: u32,
    pub line_count: u32,
}

#[derive(Clone, Debug)]
pub struct ExpandedSource {
    pub source: String,
    segments: Vec<SourceSegment>,
}

impl ExpandedSource {
    pub fn map_line(&self, line: u32) -> (String, u32) {
        for segment in &self.segments {
            if line >= segment.start_line && line < segment.start_line + segment.line_count {
                return (segment.file.clone(), line - segment.start_line + 1);
            }
        }
        self.segments
            .last()
            .map(|segment| (segment.file.clone(), line))
            .unwrap_or_else(|| ("<editor>".into(), line))
    }
}

#[derive(Clone, Debug)]
pub struct LocatedDiagnostic {
    pub file: String,
    pub line: u32,
    pub column: u32,
    pub end_column: u32,
    pub diagnostic: Diagnostic,
}

fn locate(expanded: &ExpandedSource, diagnostic: &Diagnostic) -> LocatedDiagnostic {
    let length = expanded.source.len();
    let start = (diagnostic.span.start as usize).min(length);
    let end = (diagnostic.span.end as usize).min(length);
    let combined_line = diagnostic.line.unwrap_or_else(|| {
        expanded
            .source
            .get(..start)
            .map(|text| text.bytes().filter(|byte| *byte == b'\n').count() as u32 + 1)
            .unwrap_or(1)
    });
    let last_line = expanded.source.lines().count().max(1) as u32;
    let (file, line) = expanded.map_line(combined_line.min(last_line));
    let line_start = expanded
        .source
        .get(..start)
        .and_then(|text| text.rfind('\n'))
        .map(|index| index + 1)
        .unwrap_or(0);
    let column = expanded
        .source
        .get(line_start..start)
        .map(|text| text.chars().count() as u32 + 1)
        .unwrap_or(1);
    let end_column = expanded
        .source
        .get(line_start..end)
        .map(|text| text.chars().count() as u32 + 1)
        .unwrap_or(column + 1);
    LocatedDiagnostic {
        file,
        line,
        column,
        end_column,
        diagnostic: diagnostic.clone(),
    }
}

fn collect_coal_files(dir: &Path, files: &mut Vec<PathBuf>) -> Result<(), ProjectError> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        if file_type.is_symlink() {
            continue;
        }
        let path = entry.path();
        if file_type.is_dir() {
            collect_coal_files(&path, files)?;
        } else if path.extension().and_then(|value| value.to_str()) == Some("cortex") {
            files.push(path);
        }
    }
    Ok(())
}

#[derive(Debug)]
pub enum ProjectError {
    MissingManifest { path: PathBuf },
    AlreadyExists(PathBuf),
    MissingModule { name: String, from: String },
    InvalidImport { file: String, line: String },
    ImportDepth(PathBuf),
    UnsafePath(PathBuf),
    Io(std::io::Error),
    Manifest(ManifestError),
}

impl std::fmt::Display for ProjectError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingManifest { path } => {
                write!(
                    formatter,
                    "no {MANIFEST_FILE} found from {}",
                    path.display()
                )
            }
            Self::AlreadyExists(path) => write!(formatter, "{} already exists", path.display()),
            Self::MissingModule { name, from } => {
                write!(
                    formatter,
                    "module '{name}' used by {from} is not installed; looked next to the file, in packages/, plugins/ and src/"
                )
            }
            Self::InvalidImport { file, line } => {
                write!(formatter, "invalid import in {file}: {line}")
            }
            Self::ImportDepth(path) => {
                write!(formatter, "import depth exceeded at {}", path.display())
            }
            Self::UnsafePath(path) => {
                write!(formatter, "{} escapes the project root", path.display())
            }
            Self::Io(error) => write!(formatter, "{error}"),
            Self::Manifest(error) => write!(formatter, "{error}"),
        }
    }
}

impl std::error::Error for ProjectError {}

impl From<std::io::Error> for ProjectError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<ManifestError> for ProjectError {
    fn from(error: ManifestError) -> Self {
        Self::Manifest(error)
    }
}

#[derive(Debug)]
pub struct ProjectRunFailure {
    pub output: String,
    pub diagnostics: Vec<LocatedDiagnostic>,
}

#[derive(Debug)]
pub enum RunFailureOrProjectError {
    Project(ProjectError),
    Run(ProjectRunFailure),
}

impl std::fmt::Display for RunFailureOrProjectError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Project(error) => write!(formatter, "{error}"),
            Self::Run(failure) => {
                let message = failure
                    .diagnostics
                    .first()
                    .map(|diagnostic| diagnostic.diagnostic.message_en.as_str())
                    .unwrap_or("runtime error");
                write!(formatter, "{message}")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn project(files: &[(&str, &str)]) -> (TempDir, Project) {
        let dir = TempDir::new().unwrap();
        fs::write(
            dir.path().join(MANIFEST_FILE),
            "name = \"demo\"\nversion = \"0.1.0\"\nentry = \"main.cortex\"\n",
        )
        .unwrap();
        for (path, source) in files {
            let full = dir.path().join(path);
            if let Some(parent) = full.parent() {
                fs::create_dir_all(parent).unwrap();
            }
            fs::write(full, source).unwrap();
        }
        let project = Project::open(dir.path()).unwrap();
        (dir, project)
    }

    #[test]
    fn imports_a_package_module() {
        let (_dir, project) = project(&[
            (
                "packages/mathx.cortex",
                "func sum values {\n  set total to 0\n  for each value in values {\n    set total to total + value\n  }\n  return total\n}\n",
            ),
            ("main.cortex", "use mathx\nshow sum([1, 2, 3, 4])\n"),
        ]);
        let result = project
            .run_source("use mathx\nshow sum([1, 2, 3, 4])\n", "main.cortex")
            .unwrap();
        assert_eq!(result.output, "10\n");
    }

    #[test]
    fn missing_module_is_reported() {
        let (_dir, project) = project(&[("main.cortex", "use missing\nshow 1\n")]);
        let error = project
            .run_source("use missing\nshow 1\n", "main.cortex")
            .unwrap_err();
        assert!(error.to_string().contains("not installed"));
    }

    #[test]
    fn maps_diagnostics_back_to_the_package_file() {
        let (_dir, project) = project(&[
            ("packages/bad.cortex", "# bad\nshow 1 +\n"),
            ("main.cortex", "use bad\nshow 2\n"),
        ]);
        let diagnostics = project
            .check_source("use bad\nshow 2\n", "main.cortex")
            .unwrap();
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].file, "packages/bad.cortex");
        assert_eq!(diagnostics[0].line, 2);
    }

    #[test]
    fn keeps_import_line_numbers_for_the_caller() {
        let (_dir, project) = project(&[
            (
                "packages/mathx.cortex",
                "func sum values {\n  return values[0]\n}\n",
            ),
            ("main.cortex", "use mathx\nshow 1 +\n"),
        ]);
        let diagnostics = project
            .check_source("use mathx\nshow 1 +\n", "main.cortex")
            .unwrap();
        assert_eq!(diagnostics[0].file, "main.cortex");
        assert_eq!(diagnostics[0].line, 2);
    }
}

#[cfg(test)]
mod path_tests {
    use super::*;
    use tempfile::TempDir;

    fn project(dir: &TempDir) -> Project {
        fs::write(dir.path().join(MANIFEST_FILE), "name = \"demo\"\n").unwrap();
        fs::write(dir.path().join("main.cortex"), "show 1\n").unwrap();
        Project::open(dir.path()).unwrap()
    }

    #[test]
    fn rejects_parent_directory_imports() {
        let dir = TempDir::new().unwrap();
        let project = project(&dir);
        let outside = dir.path().parent().unwrap().join("outside-cortex.cortex");
        fs::write(&outside, "show 2\n").unwrap();
        let error = project
            .run_source("use ../outside-cortex\nshow 1\n", "main.cortex")
            .unwrap_err();
        assert!(error.to_string().contains("not installed"));
        let _ = fs::remove_file(outside);
    }

    #[test]
    fn rejects_absolute_import_paths() {
        let dir = TempDir::new().unwrap();
        let project = project(&dir);
        let error = project
            .run_source("use /etc/passwd\nshow 1\n", "main.cortex")
            .unwrap_err();
        assert!(error.to_string().contains("not installed"));
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinked_imports_that_escape_the_project() {
        use std::os::unix::fs::symlink;
        let dir = TempDir::new().unwrap();
        let project = project(&dir);
        let outside = dir.path().parent().unwrap().join("outside-link.cortex");
        fs::write(&outside, "show 2\n").unwrap();
        fs::create_dir_all(dir.path().join("packages")).unwrap();
        symlink(&outside, dir.path().join("packages/link.cortex")).unwrap();
        let error = project
            .run_source("use link\nshow 1\n", "main.cortex")
            .unwrap_err();
        assert!(error.to_string().contains("not installed"));
        let _ = fs::remove_file(outside);
    }
}

#[cfg(test)]
mod containment_tests {
    use super::*;
    use tempfile::TempDir;

    #[cfg(unix)]
    #[test]
    fn rejects_a_symlinked_entry_that_escapes_the_project() {
        use std::os::unix::fs::symlink;
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join(MANIFEST_FILE), "name = \"demo\"\n").unwrap();
        let outside = dir.path().parent().unwrap().join("outside-entry.cortex");
        fs::write(&outside, "show 1\n").unwrap();
        symlink(&outside, dir.path().join("main.cortex")).unwrap();
        let project = Project::open(dir.path()).unwrap();
        let error = project.source().unwrap_err();
        assert!(error.to_string().contains("escapes the project"));
        let _ = fs::remove_file(outside);
    }

    #[cfg(unix)]
    #[test]
    fn rejects_a_symlinked_manifest_that_escapes_the_project() {
        use std::os::unix::fs::symlink;
        let dir = TempDir::new().unwrap();
        let outside = dir.path().parent().unwrap().join("outside-manifest.toml");
        fs::write(&outside, "name = \"demo\"\n").unwrap();
        symlink(&outside, dir.path().join(MANIFEST_FILE)).unwrap();
        let error = Project::open(dir.path()).unwrap_err();
        assert!(error.to_string().contains("escapes the project"));
        let _ = fs::remove_file(outside);
    }
}

#[cfg(test)]
mod test_discovery_tests {
    use super::*;
    use tempfile::TempDir;

    #[cfg(unix)]
    #[test]
    fn test_discovery_skips_symlinked_files() {
        use std::os::unix::fs::symlink;
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join(MANIFEST_FILE), "name = \"demo\"\n").unwrap();
        fs::create_dir_all(dir.path().join("tests")).unwrap();
        let outside = dir.path().parent().unwrap().join("outside-test.cortex");
        fs::write(&outside, "show 1\n").unwrap();
        symlink(&outside, dir.path().join("tests/link.cortex")).unwrap();
        let project = Project::open(dir.path()).unwrap();
        assert!(project.tests().unwrap().is_empty());
        let _ = fs::remove_file(outside);
    }
}
