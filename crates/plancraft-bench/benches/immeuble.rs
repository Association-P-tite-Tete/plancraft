//! `cargo bench -p plancraft-bench --bench immeuble` : médianes des sept opérations d'édition et de
//! calcul sur l'immeuble de 20 logements, comparées à `seuils.toml` (S26.1/REQ-03 à REQ-10).
//! Sort en échec en nommant chaque opération au-delà de son seuil, après avoir écrit son profil
//! (piles repliées, lisibles par `inferno-flamegraph`) dans le dossier du banc.
//! `PLANCRAFT_BENCH_SEUILS` : autre fichier de seuils (test du verdict, REQ-09).

use plancraft_bench::immeuble::{self, Seuils};

fn main() {
    // `cargo test --benches` passe sans `--bench` : ne rien mesurer hors de `cargo bench`.
    if !std::env::args().any(|a| a == "--bench") {
        return;
    }
    let seuils = match std::env::var("PLANCRAFT_BENCH_SEUILS") {
        Ok(path) => Seuils::parse(&std::fs::read_to_string(&path).expect("seuils"))
            .unwrap_or_else(|e| panic!("{path} : {e}")),
        Err(_) => Seuils::depot(),
    };
    let mut b = immeuble::immeuble();
    let mesures = immeuble::mesurer(&mut b);
    print!("{}", immeuble::rapport(&mesures, &seuils));
    if let Ok(summary) = std::env::var("GITHUB_STEP_SUMMARY") {
        use std::io::Write as _;
        if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(summary) {
            let _ = writeln!(
                f,
                "\n### Immeuble 20 logements\n\n{}",
                immeuble::rapport(&mesures, &seuils)
            );
        }
    }
    let over = immeuble::depassements(&mesures, &seuils);
    if over.is_empty() {
        return;
    }
    for m in &over {
        let path = immeuble::profil(&mut b, &m.operation);
        eprintln!(
            "seuil dépassé : {} ({:.1} ms > {:.0} ms), profil : {}",
            m.operation,
            m.median_ms,
            seuils.get(&m.operation),
            path.map_or_else(|| "indisponible".to_owned(), |p| p.display().to_string())
        );
    }
    std::process::exit(1);
}
