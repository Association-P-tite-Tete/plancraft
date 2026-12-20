//! Bloc `.plancraft-block` : même lecture que `block.import` (S26.2/REQ-02).
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = plancraft_commands::block::read_block_file(data);
});
