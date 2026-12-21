//! Archive `.plancraft` : même lecture que `project.open` (S26.2/REQ-02).
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = plancraft_model::read_archive(data);
});
