use cortex_vm::value::ClosureValue;
use cortex_vm::{Heap, Object, Value};

#[test]
fn allocates_and_reads_strings() {
    let mut heap = Heap::new();
    let id = heap.alloc(Object::Str("مرحبا".into()));
    assert_eq!(heap.get(id), &Object::Str("مرحبا".into()));
    assert_eq!(heap.live(), 1);
}

#[test]
fn collects_an_unreachable_cycle() {
    let mut heap = Heap::new();
    let id = heap.alloc(Object::List(vec![]));
    if let Object::List(items) = heap.get_mut(id) {
        items.push(Value::Obj(id));
    }
    assert_eq!(heap.collect(&[]), 1);
    assert!(!heap.is_alive(id));
}

#[test]
fn keeps_reachable_objects() {
    let mut heap = Heap::new();
    let id = heap.alloc(Object::Str("x".into()));
    assert_eq!(heap.collect(&[Value::Obj(id)]), 0);
    assert!(heap.is_alive(id));
}

#[test]
fn collects_dict_class_instance_and_future_cycles() {
    use cortex_vm::value::{ClassValue, FutureState, FutureValue, InstanceValue};

    let mut heap = Heap::new();
    let key = heap.alloc(Object::Str("self".into()));
    let dict = heap.alloc(Object::Dict(vec![(Value::Obj(key), Value::Null)].into()));
    if let Object::Dict(entries) = heap.get_mut(dict) {
        entries[0].1 = Value::Obj(dict);
    }
    let class = heap.alloc(Object::Class(ClassValue {
        name: "A".into(),
        base: None,
        methods: vec![],
    }));
    if let Object::Class(value) = heap.get_mut(class) {
        value.base = Some(class);
    }
    let instance = heap.alloc(Object::Instance(InstanceValue {
        class,
        fields: vec![],
    }));
    if let Object::Instance(value) = heap.get_mut(instance) {
        value.fields.push(("self".into(), Value::Obj(instance)));
    }
    let future = heap.alloc(Object::Future(FutureValue {
        state: FutureState::Fulfilled(Value::Null),
    }));
    if let Object::Future(value) = heap.get_mut(future) {
        value.state = FutureState::Fulfilled(Value::Obj(future));
    }

    assert_eq!(heap.collect(&[]), 5);
    assert!(!heap.is_alive(dict));
    assert!(!heap.is_alive(class));
    assert!(!heap.is_alive(instance));
    assert!(!heap.is_alive(future));
}

#[test]
fn traces_cells_and_closure_captures() {
    let mut heap = Heap::new();
    let inner = heap.alloc(Object::Str("kept".into()));
    let cell = heap.alloc(Object::Cell(Value::Obj(inner)));
    let closure = heap.alloc(Object::Closure(ClosureValue {
        proto: 0,
        is_async: false,
        captures: vec![Value::Obj(cell)],
    }));

    assert_eq!(heap.collect(&[Value::Obj(closure)]), 0);
    assert!(heap.is_alive(inner));
    assert_eq!(heap.collect(&[]), 3);
}
