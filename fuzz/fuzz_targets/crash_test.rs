//! Cible de contrôle du signalement (S26.2/REQ-07) : panique sur une entrée qui commence par
//! `PLANCRAFT-CRASH`. Lancée seulement à la demande (workflow `fuzz.yml`, entrée `crash_test`),
//! jamais la nuit.
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if data.starts_with(b"PLANCRAFT-CRASH") {
        panic!("plantage simulé");
    }
});
