//! `spike-krilla-a0 [police.ttf] [dossier]` : écrit plan-a0.pdf, plan-a0-pdfa2b.pdf et
//! plan-a0-motif.pdf (hachures par motif, pour comparaison).

use std::time::Instant;

use spike_krilla_a0::{ecrire, plan_de_test, Hachure, Variante};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let police = args
        .get(1)
        .cloned()
        .unwrap_or_else(|| "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf".into());
    let dossier = args.get(2).cloned().unwrap_or_else(|| "sortie".into());
    std::fs::create_dir_all(&dossier).expect("dossier de sortie");
    let ttf = std::fs::read(&police).expect("police");
    let plan = plan_de_test();
    for (variante, hachure, nom) in [
        (Variante::Pdf17, Hachure::Lignes, "plan-a0.pdf"),
        (Variante::PdfA2b, Hachure::Lignes, "plan-a0-pdfa2b.pdf"),
        (Variante::Pdf17, Hachure::Motif, "plan-a0-motif.pdf"),
    ] {
        let mut temps = Vec::new();
        let mut octets = Vec::new();
        for _ in 0..5 {
            let t = Instant::now();
            octets = ecrire(&plan, ttf.clone(), variante, hachure).expect("écriture");
            temps.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        temps.sort_by(f64::total_cmp);
        std::fs::write(format!("{dossier}/{nom}"), &octets).expect("écriture du fichier");
        println!(
            "{nom} : {} octets, génération médiane {:.1} ms, max {:.1} ms",
            octets.len(),
            temps[2],
            temps[4]
        );
    }
}
