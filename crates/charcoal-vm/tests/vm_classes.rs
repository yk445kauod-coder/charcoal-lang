mod support;
use support::run;

#[test]
fn constructs_instances_and_calls_methods() {
    let src = "class Person:\n  func init name:\n    me.name = name\n  func greet:\n    show \"Hi \" + me.name\np = Person(\"Ali\")\np.greet()\n";
    let (out, value) = run(src);
    assert!(value.is_ok(), "{value:?}");
    assert_eq!(out, "Hi Ali\n");
}

#[test]
fn class_without_init_constructs() {
    let src = "class Empty:\n  func value:\n    return 7\ne = Empty()\nshow e.value()\n";
    let (out, value) = run(src);
    assert!(value.is_ok(), "{value:?}");
    assert_eq!(out, "7\n");
}

#[test]
fn inherited_methods_and_overrides_work() {
    let src = "class A:\n  func speak:\n    show \"a\"\nclass B inherit A:\n  func speak:\n    show \"b\"\nb = B()\nb.speak()\n";
    let (out, value) = run(src);
    assert!(value.is_ok(), "{value:?}");
    assert_eq!(out, "b\n");
}

#[test]
fn inherited_method_without_override_runs_base() {
    let src = "class A:\n  func speak:\n    show \"a\"\nclass B inherit A:\n  func other:\n    return 1\nb = B()\nb.speak()\n";
    let (out, value) = run(src);
    assert!(value.is_ok(), "{value:?}");
    assert_eq!(out, "a\n");
}

#[test]
fn missing_method_is_charcoal304() {
    let src = "class A:\n  func ok:\n    return 1\na = A()\na.nope()\n";
    let (_, value) = run(src);
    assert_eq!(value.unwrap_err().code, "CHC304");
}

#[test]
fn inherited_init_and_explicit_init_return() {
    let src = "class Base:\n  func init name:\n    me.name = name\n    return 99\nclass Child inherit Base:\n  func label:\n    return me.name\nc = Child(\"Zed\")\nshow c.label()\n";
    let (out, value) = run(src);
    assert!(value.is_ok(), "{value:?}");
    assert_eq!(out, "Zed\n");
}
