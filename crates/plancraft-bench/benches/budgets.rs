//! `cargo bench -p plancraft-bench --bench budgets` : médiane d'ouverture sur 10 ouvertures,
//! temps de trame p99 en plan et en 3D sur l'immeuble R+8, verdict des budgets (S00.5/REQ-07).

use plancraft_bench::{
    house, measure_frames, measure_open, tower, write_reference, Report, FRAME_RUNS, OPEN_RUNS,
};

fn main() {
    // `cargo test --benches` passe `--bench` absent : ne rien mesurer hors de `cargo bench`.
    if !std::env::args().any(|a| a == "--bench") {
        return;
    }
    let house_path = write_reference("maison-r1-cave", house);
    let mut t = tower();
    let tower_path = plancraft_bench::work_dir().join("immeuble-r8.plancraft");
    t.save(&tower_path);
    let report = Report {
        open_house: measure_open(&house_path, OPEN_RUNS),
        open_tower: measure_open(&tower_path, OPEN_RUNS),
        frames: measure_frames(t.project(), FRAME_RUNS),
        wasm_gzip_bytes: None,
    };
    let verdict = report.check(None);
    print!("{}", report.markdown(None, &verdict));
}
