use std::path::Path;

use charcoal_runtime::run_source_capture;

use crate::load_cases;

#[derive(Debug)]
pub struct CaseResult {
    pub name: String,
    pub passed: bool,
    pub detail: String,
}

pub fn run_cases(root: &Path) -> Vec<CaseResult> {
    let cases = match load_cases(root) {
        Ok(cases) => cases,
        Err(error) => {
            return vec![CaseResult {
                name: "<load>".into(),
                passed: false,
                detail: error.to_string(),
            }];
        }
    };
    cases
        .into_iter()
        .map(|case| {
            let (stdout, stderr, exit_code) = match run_source_capture(&case.source, &case.name) {
                Ok(result) => (result.output, String::new(), 0),
                Err(failure) => (
                    failure.output,
                    failure
                        .diagnostics
                        .iter()
                        .map(|diagnostic| format!("{}\n", diagnostic.code))
                        .collect(),
                    1,
                ),
            };
            let passed =
                stdout == case.stdout && stderr == case.stderr && exit_code == case.exit_code;
            let detail = if passed {
                String::new()
            } else {
                format!(
                    "expected stdout={:?} stderr={:?} exit={}, got stdout={:?} stderr={:?} exit={}",
                    case.stdout, case.stderr, case.exit_code, stdout, stderr, exit_code
                )
            };
            CaseResult {
                name: case.name,
                passed,
                detail,
            }
        })
        .collect()
}
