use assert_cmd::Command;
use predicates::prelude::*;

#[test]
fn templates_render_filters_blocks_and_inheritance() {
    let dir = tempfile::tempdir().unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(dir.path())
        .args(["new", "app"])
        .assert()
        .success();
    let project = dir.path().join("app");
    std::fs::create_dir(project.join("templates")).unwrap();
    std::fs::write(
        project.join("templates/base.html"),
        "<html><body>{% block content %}base{% endblock %}</body></html>",
    )
    .unwrap();
    std::fs::write(
        project.join("templates/child.html"),
        r#"{% extends "base.html" %}{% block content %}{{ title|upper }} {{ items|join(", ") }}{% endblock %}"#,
    )
    .unwrap();
    std::fs::write(
        project.join("main.cortex"),
        r#"show template_render_dir("templates", "child.html", {"title": "hello", "items": ["a", "b"]})
show template_render("{{ user.name }}", {"user": {"name": "Cortex"}})
show template_render("{% if ok %}yes{% else %}no{% endif %}", {"ok": true})
show template_render("{{ value }}", {"value": "<b>"})
"#,
    )
    .unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(&project)
        .args(["run", "main.cortex"])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "<html><body>HELLO a, b</body></html>\nCortex\nyes\n&lt;b&gt;\n",
        ));
}

#[test]
fn templates_reject_parent_paths() {
    let dir = tempfile::tempdir().unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(dir.path())
        .args(["new", "app"])
        .assert()
        .success();
    let project = dir.path().join("app");
    std::fs::create_dir(project.join("templates")).unwrap();
    std::fs::write(dir.path().join("secret.txt"), "secret").unwrap();
    std::fs::write(
        project.join("main.cortex"),
        r#"show template_render_dir("templates", "../secret.txt", {})
"#,
    )
    .unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(&project)
        .args(["run", "main.cortex"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("CTX315"));
}
