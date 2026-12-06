//! `spike-ifc-min [fichier]` : écrit le fichier IFC 4 du spike (sortie/spike-s00-10.ifc).

fn main() {
    let chemin = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "sortie/spike-s00-10.ifc".into());
    if let Some(d) = std::path::Path::new(&chemin).parent() {
        std::fs::create_dir_all(d).expect("dossier");
    }
    let t = std::time::Instant::now();
    let ifc = spike_ifc_min::ecrire_ifc("2026-12-06T00:00:00");
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    std::fs::write(&chemin, &ifc).expect("écriture");
    println!(
        "{chemin} : {} octets, {} lignes, écrit en {ms:.2} ms",
        ifc.len(),
        ifc.lines().count()
    );
}
