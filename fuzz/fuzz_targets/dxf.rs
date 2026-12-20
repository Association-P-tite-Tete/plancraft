//! DXF ASCII : même lecture que `underlay.import_dxf` (S26.2/REQ-02).
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = plancraft_io::dxf::read(data, None);
});
