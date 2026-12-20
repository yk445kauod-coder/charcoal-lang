use assert_cmd::Command;
use predicates::prelude::*;

#[test]
fn html_selectors_and_invalid_selector() {
    let dir = tempfile::tempdir().unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(dir.path())
        .args(["new", "app"])
        .assert()
        .success();
    let project = dir.path().join("app");
    std::fs::write(
        project.join("main.cortex"),
        r#"set html to "<div><a href='/one'>One</a><a href='/two'>Two</a></div>"
show html_select_text(html, "a")
show html_select_attr(html, "a", "href")
show html_select(html, "a")[1]["tag"]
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
            "[\"One\", \"Two\"]\n[\"/one\", \"/two\"]\na\n",
        ));
    std::fs::write(
        project.join("main.cortex"),
        r#"show html_select_text("<p>x</p>", "p[")
"#,
    )
    .unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(&project)
        .args(["run", "main.cortex"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("CTX316"));
}
