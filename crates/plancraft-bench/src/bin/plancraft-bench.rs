//! Banc de performance (S00.5) pour la CI : mesure, compare aux budgets et à la branche
//! principale, écrit le rapport JSON et le résumé Markdown.
//!
//! `plancraft-bench [--out rapport.json] [--baseline main.json] [--wasm fichier.wasm]
//! [--summary resume.md] [--no-frames]`
//!
//! Code de sortie 1 si un budget est dépassé (REQ-04, REQ-09) ; une régression de plus de 20 %
//! par rapport à `--baseline` est signalée par une annotation `::warning::` (REQ-05).

use std::path::PathBuf;
use std::process::ExitCode;

use plancraft_bench::{
    gzip_size, house, measure_frames, measure_open, measure_sun_step, tower, write_reference,
    Frames, Report, FRAME_RUNS, OPEN_RUNS, SUN_STEP_RUNS,
};

fn main() -> ExitCode {
    let mut out = None;
    let mut baseline = None;
    let mut wasm = None;
    let mut summary = None;
    let mut frames = true;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut value = || {
            args.next()
                .map(PathBuf::from)
                .expect("valeur d'option manquante")
        };
        match a.as_str() {
            "--out" => out = Some(value()),
            "--baseline" => baseline = Some(value()),
            "--wasm" => wasm = Some(value()),
            "--summary" => summary = Some(value()),
            "--no-frames" => frames = false,
            other => {
                eprintln!("option inconnue : {other}");
                return ExitCode::from(2);
            }
        }
    }
    let house_path = write_reference("maison-r1-cave", house);
    let mut builder = tower();
    let tower_path = plancraft_bench::work_dir().join("immeuble-r8.plancraft");
    builder.save(&tower_path);
    let report = Report {
        open_house: measure_open(&house_path, OPEN_RUNS),
        open_tower: measure_open(&tower_path, OPEN_RUNS),
        frames: if frames {
            measure_frames(builder.project(), FRAME_RUNS).map(|f| Frames {
                sun_step: measure_sun_step(&tower_path, SUN_STEP_RUNS),
                ..f
            })
        } else {
            None
        },
        wasm_gzip_bytes: wasm.map(|p| gzip_size(&p).expect("lecture du wasm")),
    };
    let base: Option<Report> = baseline.and_then(|p| match std::fs::read(&p) {
        Ok(b) => serde_json::from_slice(&b).ok(),
        Err(_) => {
            eprintln!(
                "pas de résultat de référence ({}) : pas de comparaison",
                p.display()
            );
            None
        }
    });
    let verdict = report.check(base.as_ref());
    let md = report.markdown(base.as_ref(), &verdict);
    print!("{md}");
    for w in &verdict.warnings {
        println!("::warning title=Banc de performance::{w}");
    }
    for f in &verdict.failures {
        println!("::error title=Banc de performance::{f}");
    }
    if let Some(p) = out {
        std::fs::write(&p, serde_json::to_vec_pretty(&report).expect("JSON")).expect("rapport");
    }
    if let Some(p) = summary {
        use std::io::Write as _;
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&p)
            .expect("résumé");
        f.write_all(md.as_bytes()).expect("résumé");
    }
    if verdict.failures.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
