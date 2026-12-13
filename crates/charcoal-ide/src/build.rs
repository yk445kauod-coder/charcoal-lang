use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use charcoal_engine::Project;
use serde::{Deserialize, Serialize};

use crate::api::{ApiError, ApiResult, AppState};

const WASM_RUNTIME: &[u8] = include_bytes!("../assets/charcoal_wasm.wasm");
const BUNDLE_MAGIC: &[u8; 16] = b"CHARCOALBUNDLE\0\0";

#[derive(Serialize)]
pub struct TargetInfo {
    id: &'static str,
    label_ar: &'static str,
    label_en: &'static str,
    description_ar: &'static str,
    available: bool,
    requirement: Option<&'static str>,
}

pub fn targets() -> Vec<TargetInfo> {
    vec![
        TargetInfo {
            id: "exe",
            label_ar: "Windows EXE",
            label_en: "Windows EXE",
            description_ar: "ملف تنفيذي مستقل لويندوز، يعمل بدون تثبيت CharCoal.",
            available: cfg!(windows),
            requirement: (!cfg!(windows)).then_some("يتطلب تشغيل الـ IDE على Windows"),
        },
        TargetInfo {
            id: "linux",
            label_ar: "Linux",
            label_en: "Linux binary",
            description_ar: "ملف تنفيذي مستقل لينكس، بدون أي runtime خارجي.",
            available: cfg!(target_os = "linux"),
            requirement: (!cfg!(target_os = "linux")).then_some("يتطلب تشغيل الـ IDE على Linux"),
        },
        TargetInfo {
            id: "macapp",
            label_ar: "تطبيق macOS",
            label_en: "macOS app",
            description_ar: "حزمة .app أصلية لـ macOS مع Info.plist.",
            available: cfg!(target_os = "macos"),
            requirement: (!cfg!(target_os = "macos")).then_some("يتطلب تشغيل الـ IDE على macOS"),
        },
        TargetInfo {
            id: "wasm",
            label_ar: "WASM",
            label_en: "WebAssembly",
            description_ar: "رانتايم CharCoal مضغوط إلى WASM مع ملف bytecode للتطبيق.",
            available: true,
            requirement: None,
        },
        TargetInfo {
            id: "web",
            label_ar: "Web Dist",
            label_en: "Web dist",
            description_ar: "مجلد ويب جاهز: HTML + WASM + bytecode، يعمل من أي static host.",
            available: true,
            requirement: None,
        },
        TargetInfo {
            id: "apk",
            label_ar: "Android / APK",
            label_en: "Android APK",
            description_ar: "مشروع Android WebView؛ يبني APK تلقائيًا عند توفر Android SDK وGradle.",
            available: true,
            requirement: Some("لبناء APK يلزم Android SDK وGradle"),
        },
    ]
}

pub async fn list_targets() -> Json<Vec<TargetInfo>> {
    Json(targets())
}

#[derive(Deserialize)]
pub struct BuildRequest {
    target: String,
    source: Option<String>,
    name: Option<String>,
}

#[derive(Serialize)]
pub struct BuildResponse {
    ok: bool,
    target: String,
    output_dir: String,
    files: Vec<String>,
    message: String,
    log: String,
}

pub async fn build(
    State(state): State<Arc<AppState>>,
    Json(request): Json<BuildRequest>,
) -> ApiResult<Json<BuildResponse>> {
    let target = request.target.as_str();
    let Some(info) = targets().into_iter().find(|item| item.id == target) else {
        return Err(ApiError::bad(format!("هدف بناء غير معروف: {target}")));
    };
    if !info.available {
        return Err(ApiError::bad(
            info.requirement
                .unwrap_or("هذا الهدف غير متاح على هذا الجهاز"),
        ));
    }
    let project = Project::open(&state.root)
        .map_err(|error| ApiError::bad(format!("تعذر فتح المشروع: {error}")))?;
    let (source, name) = match request.source {
        Some(source) => (
            source,
            request.name.unwrap_or_else(|| "main.coal".to_string()),
        ),
        None => {
            let source = project
                .source()
                .map_err(|error| ApiError::bad(format!("تعذر قراءة ملف الدخول: {error}")))?;
            (source, project.entry_path().display().to_string())
        }
    };
    let expanded = project
        .expand_source(&source, &name)
        .map_err(|error| ApiError::bad(format!("تعذر توسيع الوحدات: {error}")))?;
    let module = charcoal_runtime::compile_source(&expanded.source, &name)
        .map_err(|diagnostics| ApiError::bad(render_diagnostics(&diagnostics)))?;
    let bytecode = charcoal_bytecode::serialize(&module);
    let display_name = project.manifest().name.clone();
    let app_name = safe_name(&display_name);
    let dist = project.root().join("dist");
    let result = match target {
        "exe" | "linux" | "macapp" => build_native(target, &dist, &app_name, &bytecode),
        "wasm" => build_wasm(&dist, &app_name, &bytecode),
        "web" => build_web(&dist, &display_name, &bytecode, None),
        "apk" => build_apk(&dist, &app_name, &display_name, &bytecode, true),
        _ => unreachable!(),
    }?;
    Ok(Json(result))
}

fn build_native(
    target: &str,
    dist: &Path,
    app_name: &str,
    bytecode: &[u8],
) -> ApiResult<BuildResponse> {
    let launcher = launcher_path().ok_or_else(|| {
        ApiError::internal(
            "لم أجد ملف charcoal بجانب الـ IDE. اضبط CHARCOAL_BIN أو ثبّت الحزمة الكاملة.",
        )
    })?;
    let output_dir = dist.join(target);
    fs::create_dir_all(&output_dir)
        .map_err(|error| ApiError::internal(format!("تعذر إنشاء مجلد البناء: {error}")))?;
    let mut files = Vec::new();
    let executable = if target == "exe" {
        output_dir.join(format!("{app_name}.exe"))
    } else {
        output_dir.join(app_name)
    };
    append_bundle(&launcher, bytecode, &executable)
        .map_err(|error| ApiError::internal(format!("تعذر كتابة الملف التنفيذي: {error}")))?;
    files.push(display_relative(dist, &executable));
    let message = if target == "macapp" {
        let app = output_dir.join(format!("{app_name}.app"));
        write_macos_bundle(&app, app_name, &executable)?;
        files.push(display_relative(dist, &app));
        format!("تم إنشاء تطبيق macOS: {}", app.display())
    } else {
        format!("تم إنشاء الملف التنفيذي: {}", executable.display())
    };
    Ok(BuildResponse {
        ok: true,
        target: target.into(),
        output_dir: output_dir.display().to_string(),
        files,
        message,
        log: String::new(),
    })
}

fn build_wasm(dist: &Path, app_name: &str, bytecode: &[u8]) -> ApiResult<BuildResponse> {
    let output_dir = dist.join("wasm");
    fs::create_dir_all(&output_dir)
        .map_err(|error| ApiError::internal(format!("تعذر إنشاء مجلد البناء: {error}")))?;
    let wasm = output_dir.join("charcoal.wasm");
    let app = output_dir.join(format!("{app_name}.coalc"));
    fs::write(&wasm, WASM_RUNTIME)
        .map_err(|error| ApiError::internal(format!("تعذر كتابة WASM: {error}")))?;
    fs::write(&app, bytecode)
        .map_err(|error| ApiError::internal(format!("تعذر كتابة bytecode: {error}")))?;
    let readme = output_dir.join("README.txt");
    fs::write(
        &readme,
        format!(
            "CharCoal WASM package\n\ncharcoal.wasm: the CharCoal VM and standard library.\n{app_name}.coalc: your compiled program.\n\nLoad both in a browser or any WASM host; no CharCoal installation is required.\n"
        ),
    )
    .map_err(|error| ApiError::internal(format!("تعذر كتابة README: {error}")))?;
    Ok(BuildResponse {
        ok: true,
        target: "wasm".into(),
        output_dir: output_dir.display().to_string(),
        files: vec![
            display_relative(dist, &wasm),
            display_relative(dist, &app),
            display_relative(dist, &readme),
        ],
        message: format!("تم إنشاء حزمة WASM: {}", output_dir.display()),
        log: String::new(),
    })
}

fn build_web(
    dist: &Path,
    title: &str,
    bytecode: &[u8],
    base: Option<&Path>,
) -> ApiResult<BuildResponse> {
    let output_dir = base
        .map(Path::to_path_buf)
        .unwrap_or_else(|| dist.join("web"));
    fs::create_dir_all(&output_dir)
        .map_err(|error| ApiError::internal(format!("تعذر إنشاء مجلد الويب: {error}")))?;
    let wasm = output_dir.join("charcoal.wasm");
    let app = output_dir.join("app.coalc");
    fs::write(&wasm, WASM_RUNTIME)
        .map_err(|error| ApiError::internal(format!("تعذر كتابة WASM: {error}")))?;
    fs::write(&app, bytecode)
        .map_err(|error| ApiError::internal(format!("تعذر كتابة bytecode: {error}")))?;
    let html = output_dir.join("index.html");
    fs::write(&html, web_index(title))
        .map_err(|error| ApiError::internal(format!("تعذر كتابة HTML: {error}")))?;
    Ok(BuildResponse {
        ok: true,
        target: "web".into(),
        output_dir: output_dir.display().to_string(),
        files: vec![
            display_relative(dist, &html),
            display_relative(dist, &wasm),
            display_relative(dist, &app),
        ],
        message: format!("تم إنشاء Web Dist: {}", output_dir.display()),
        log: String::new(),
    })
}

fn build_apk(
    dist: &Path,
    app_name: &str,
    title: &str,
    bytecode: &[u8],
    run_gradle: bool,
) -> ApiResult<BuildResponse> {
    let output_dir = dist.join("android");
    let assets = output_dir.join("app/src/main/assets/web");
    build_web(dist, title, bytecode, Some(&assets))?;
    write_android_project(&output_dir, app_name)?;
    let mut log = String::new();
    let mut apk = None;
    if run_gradle && Command::new("gradle").arg("--version").output().is_ok() {
        let output = Command::new("gradle")
            .arg("-p")
            .arg(&output_dir)
            .arg("assembleDebug")
            .output()
            .map_err(|error| ApiError::internal(format!("تعذر تشغيل Gradle: {error}")))?;
        log = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let candidate = output_dir.join("app/build/outputs/apk/debug/app-debug.apk");
        if output.status.success() && candidate.is_file() {
            let target = dist.join(format!("{app_name}.apk"));
            fs::copy(&candidate, &target)
                .map_err(|error| ApiError::internal(format!("تعذر نسخ APK: {error}")))?;
            apk = Some(target);
        }
    }
    let mut files = vec![display_relative(dist, &output_dir)];
    if let Some(apk) = &apk {
        files.push(display_relative(dist, apk));
    }
    Ok(BuildResponse {
        ok: true,
        target: "apk".into(),
        output_dir: output_dir.display().to_string(),
        files,
        message: if apk.is_some() {
            "تم بناء APK.".into()
        } else {
            "تم إنشاء مشروع Android. ثبّت Android SDK وGradle ثم شغّل gradle assembleDebug.".into()
        },
        log,
    })
}

fn launcher_path() -> Option<PathBuf> {
    if let Ok(value) = std::env::var("CHARCOAL_BIN") {
        let path = PathBuf::from(value);
        if path.is_file() {
            return Some(path);
        }
    }
    let current = std::env::current_exe().ok()?;
    let directory = current.parent()?;
    let name = if cfg!(windows) {
        "charcoal.exe"
    } else {
        "charcoal"
    };
    let candidate = directory.join(name);
    candidate.is_file().then_some(candidate)
}

fn append_bundle(launcher: &Path, bytecode: &[u8], output: &Path) -> std::io::Result<()> {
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

fn write_macos_bundle(app: &Path, name: &str, executable: &Path) -> ApiResult<()> {
    let macos = app.join("Contents/MacOS");
    fs::create_dir_all(&macos)
        .map_err(|error| ApiError::internal(format!("تعذر إنشاء حزمة .app: {error}")))?;
    fs::copy(executable, macos.join(name))
        .map_err(|error| ApiError::internal(format!("تعذر نسخ الملف التنفيذي: {error}")))?;
    let plist = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict><key>CFBundleName</key><string>{name}</string><key>CFBundleExecutable</key><string>{name}</string><key>CFBundleIdentifier</key><string>dev.charcoal.{}</string><key>CFBundleVersion</key><string>1.0.0</string><key>CFBundlePackageType</key><string>APPL</string></dict></plist>\n",
        safe_name(name)
    );
    fs::write(app.join("Contents/Info.plist"), plist)
        .map_err(|error| ApiError::internal(format!("تعذر كتابة Info.plist: {error}")))?;
    fs::write(app.join("Contents/PkgInfo"), "APPL????")
        .map_err(|error| ApiError::internal(format!("تعذر كتابة PkgInfo: {error}")))?;
    Ok(())
}

fn write_android_project(root: &Path, app_name: &str) -> ApiResult<()> {
    let package = format!("dev.charcoal.{}", android_identifier(app_name));
    let java = root
        .join("app/src/main/java")
        .join(package.replace('.', "/"));
    fs::create_dir_all(&java)
        .map_err(|error| ApiError::internal(format!("تعذر إنشاء مشروع Android: {error}")))?;
    fs::write(
        root.join("settings.gradle"),
        "pluginManagement { repositories { google(); mavenCentral(); gradlePluginPortal() } }\ndependencyResolutionManagement { repositories { google(); mavenCentral() } }\nrootProject.name = \"charcoal-app\"\ninclude ':app'\n",
    )
    .map_err(|error| ApiError::internal(format!("تعذر كتابة Gradle: {error}")))?;
    fs::write(
        root.join("build.gradle"),
        "plugins { id 'com.android.application' version '8.7.0' apply false }\n",
    )
    .map_err(|error| ApiError::internal(format!("تعذر كتابة Gradle: {error}")))?;
    fs::write(
        root.join("app/build.gradle"),
        "plugins { id 'com.android.application' }\nandroid { namespace 'PKG' compileSdk 35 defaultConfig { applicationId 'PKG' minSdk 24 targetSdk 35 versionCode 1 versionName '1.0.0' } }\n".replace("PKG", &package),
    )
    .map_err(|error| ApiError::internal(format!("تعذر كتابة Gradle: {error}")))?;
    fs::write(
        root.join("app/src/main/AndroidManifest.xml"),
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\"><application android:label=\"CharCoal\" android:theme=\"@android:style/Theme.Material.Light.NoActionBar\"><activity android:name=\".MainActivity\" android:exported=\"true\"><intent-filter><action android:name=\"android.intent.action.MAIN\"/><category android:name=\"android.intent.category.LAUNCHER\"/></intent-filter></activity></application></manifest>\n",
    )
    .map_err(|error| ApiError::internal(format!("تعذر كتابة AndroidManifest: {error}")))?;
    fs::write(
        java.join("MainActivity.java"),
        "package PKG;\nimport android.app.Activity;\nimport android.os.Bundle;\nimport android.webkit.WebView;\npublic class MainActivity extends Activity {\n  @Override protected void onCreate(Bundle state) {\n    super.onCreate(state);\n    WebView view = new WebView(this);\n    view.getSettings().setJavaScriptEnabled(true);\n    view.getSettings().setAllowFileAccess(true);\n    view.getSettings().setAllowFileAccessFromFileURLs(true);\n    view.getSettings().setAllowUniversalAccessFromFileURLs(true);\n    view.loadUrl(\"file:///android_asset/web/index.html\");\n    setContentView(view);\n  }\n}\n".replace("PKG", &package),
    )
    .map_err(|error| ApiError::internal(format!("تعذر كتابة MainActivity: {error}")))?;
    Ok(())
}

fn web_index(title: &str) -> String {
    let title = html_escape(title);
    format!(
        r#"<!doctype html>
<html lang="ar" dir="rtl">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>{title} — CharCoal</title>
<style>
:root {{ color-scheme: dark; --bg:#0b0d10; --panel:#15191e; --text:#f4f1ea; --muted:#9aa4af; --ember:#f97316; }}
* {{ box-sizing:border-box }}
body {{ margin:0; min-height:100vh; background:radial-gradient(circle at 80% 0%,#2a160b,var(--bg) 55%); color:var(--text); font:16px/1.7 system-ui,sans-serif; display:grid; place-items:center; padding:24px }}
main {{ width:min(760px,100%); background:var(--panel); border:1px solid #2a313a; border-radius:18px; padding:24px; box-shadow:0 20px 80px #0008 }}
h1 {{ margin:0 0 4px; font-size:1.4rem }} p {{ color:var(--muted); margin:0 0 18px }}
button {{ background:var(--ember); color:#160b04; border:0; border-radius:10px; padding:10px 18px; font-weight:700; cursor:pointer }}
button:disabled {{ opacity:.6; cursor:wait }}
#screen {{ display:none; max-width:100%; image-rendering:pixelated; border:1px solid #2a313a; border-radius:12px; margin-top:18px; background:#000 }}
pre {{ margin:18px 0 0; min-height:120px; max-height:50vh; overflow:auto; background:#090b0e; border:1px solid #262c34; border-radius:12px; padding:14px; white-space:pre-wrap; color:#d7e0ea }}
small {{ color:var(--muted) }}
</style>
<main>
<h1>{title}</h1>
<p>تطبيق CharCoal — يعمل داخل المتصفح عبر WebAssembly، بدون أي لغة أو runtime خارجي.</p>
<button id="run">تشغيل</button>
<canvas id="screen"></canvas>
<pre id="out" dir="auto">جاهز.</pre>
<small>CharCoal VM · WASM</small>
</main>
<script>
const out = document.getElementById('out');
document.getElementById('run').onclick = async () => {{
  const button = document.getElementById('run');
  button.disabled = true; out.textContent = '...';
  try {{
    const [wasm, bytecode] = await Promise.all([
      fetch('charcoal.wasm').then(r => r.arrayBuffer()),
      fetch('app.coalc').then(r => r.arrayBuffer()),
    ]);
    const {{ instance }} = await WebAssembly.instantiate(wasm, {{}});
    const e = instance.exports;
    const bytes = new Uint8Array(bytecode);
    const ptr = e.charcoal_alloc(bytes.length);
    new Uint8Array(e.memory.buffer, ptr, bytes.length).set(bytes);
    e.charcoal_run(ptr, bytes.length);
    const start = e.charcoal_output_ptr();
    const len = e.charcoal_output_len();
    const text = new TextDecoder().decode(new Uint8Array(e.memory.buffer, start, len)) || '(no output)';
    const width = e.charcoal_canvas_width();
    const height = e.charcoal_canvas_height();
    if (width > 0 && height > 0) {{
      const pixels = new Uint8ClampedArray(e.memory.buffer, e.charcoal_canvas_ptr(), e.charcoal_canvas_len()).slice();
      const screen = document.getElementById('screen');
      screen.width = width; screen.height = height; screen.style.display = 'block';
      screen.getContext('2d').putImageData(new ImageData(pixels, width, height), 0, 0);
      out.style.display = 'none';
      out.textContent = text;
    }} else {{
      document.getElementById('screen').style.display = 'none';
      out.style.display = 'block';
      out.textContent = text;
    }}
    e.charcoal_dealloc(ptr, bytes.length);
  }} catch (error) {{
    out.textContent = 'خطأ: ' + error;
  }} finally {{ button.disabled = false; }}
}};
</script>
</html>
"#
    )
}

fn html_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn render_diagnostics(diagnostics: &[charcoal_syntax::Diagnostic]) -> String {
    diagnostics
        .iter()
        .map(|diagnostic| {
            format!(
                "{}:{}:{} {}",
                diagnostic.code,
                diagnostic.line.unwrap_or(1),
                diagnostic.span.start,
                diagnostic.message_en
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn display_relative(base: &Path, path: &Path) -> String {
    path.strip_prefix(base)
        .unwrap_or(path)
        .display()
        .to_string()
}

fn android_identifier(value: &str) -> String {
    let mut name: String = value
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '_' })
        .collect();
    if name.starts_with(|ch: char| ch.is_ascii_digit()) {
        name.insert(0, '_');
    }
    if name.is_empty() || name.chars().all(|ch| ch == '_') {
        "app".into()
    } else {
        name
    }
}

fn safe_name(value: &str) -> String {
    let name: String = value
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
                ch
            } else {
                '-'
            }
        })
        .collect();
    let name = name.trim_matches('-').to_lowercase();
    if name.is_empty() {
        "charcoal-app".into()
    } else {
        name
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_has_the_requested_targets() {
        let ids: Vec<_> = targets().iter().map(|target| target.id).collect();
        for expected in ["exe", "linux", "macapp", "wasm", "web", "apk"] {
            assert!(ids.contains(&expected), "missing {expected}");
        }
    }

    #[test]
    fn web_bundle_contains_a_loader_and_runtime() {
        let dir = tempfile::tempdir().unwrap();
        let bytecode = b"fake-bytecode";
        let result = build_web(dir.path(), "Demo", bytecode, None).unwrap();
        assert!(result.ok);
        let html = fs::read_to_string(dir.path().join("web/index.html")).unwrap();
        assert!(html.contains("charcoal.wasm"));
        assert!(html.contains("app.coalc"));
        assert!(html.contains("<canvas"));
        assert!(html.contains("charcoal_canvas_width"));
        assert!(dir.path().join("web/charcoal.wasm").is_file());
        assert_eq!(
            fs::read(dir.path().join("web/app.coalc")).unwrap(),
            bytecode
        );
    }

    #[test]
    fn android_scaffold_contains_web_assets_and_activity() {
        let dir = tempfile::tempdir().unwrap();
        let bytecode = b"fake-bytecode";
        let result = build_apk(dir.path(), "demo", "Demo", bytecode, false).unwrap();
        assert!(result.ok);
        let root = dir.path().join("android");
        assert!(root.join("settings.gradle").is_file());
        assert!(root.join("app/src/main/assets/web/index.html").is_file());
        assert!(root.join("app/src/main/assets/web/charcoal.wasm").is_file());
        assert_eq!(
            fs::read(root.join("app/src/main/assets/web/app.coalc")).unwrap(),
            bytecode
        );
        let activity =
            fs::read_to_string(root.join("app/src/main/java/dev/charcoal/demo/MainActivity.java"))
                .unwrap();
        assert!(activity.contains("file:///android_asset/web/index.html"));
    }

    #[test]
    fn names_are_safe_for_paths_and_bundle_ids() {
        assert_eq!(safe_name("My App!"), "my-app");
        assert_eq!(safe_name("???"), "charcoal-app");
        assert_eq!(android_identifier("my-app"), "my_app");
        assert_eq!(android_identifier("3d-game"), "_3d_game");
    }
}
