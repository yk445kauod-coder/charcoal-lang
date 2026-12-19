use cortex_vm::Host;

struct BareHost;

impl Host for BareHost {
    fn write(&mut self, _text: &str) {}
    fn read_line(&mut self, _prompt: &str) -> Option<String> {
        None
    }
}

#[cfg(unix)]
#[test]
fn read_file_and_read_bytes_reject_devices_and_fifos() {
    let mut host = BareHost;
    assert!(host.read_file("/dev/null").is_err());
    assert!(host.read_bytes("/dev/zero").is_err());
    assert!(host.read_bytes("/dev/urandom").is_err());
}
