//! `project.json` : version, migrations, schéma puis désérialisation (S26.2/REQ-02).
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = plancraft_model::read_project(data);
});
