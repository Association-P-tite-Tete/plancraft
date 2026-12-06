//! Banc natif S00.8 : `cargo run --release` (option : nombre de murs, 1000 par défaut).

use std::time::Instant;

use spike_manifold::*;

fn mesurer<T>(f: impl Fn() -> T, tours: usize) -> (T, Vec<f64>) {
    let mut temps = Vec::with_capacity(tours);
    let mut dernier = None;
    for _ in 0..tours {
        let t = Instant::now();
        dernier = Some(f());
        temps.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    temps.sort_by(f64::total_cmp);
    (dernier.unwrap(), temps)
}

fn ligne(nom: &str, b: &Bilan, t: &[f64]) {
    println!(
        "| {nom} | {} | {} | {:.3} | {} | {} | {:.0} | {:.0} |",
        b.triangles,
        b.sommets,
        b.volume,
        b.ferme,
        b.genre,
        t[t.len() / 2],
        t[t.len() - 1]
    );
}

fn main() {
    let n: usize = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(1000);
    let (murs, baies) = cas_de_test(n);
    println!(
        "Cas : {} murs, {} baies, {} cœurs logiques",
        murs.len(),
        baies.len(),
        std::thread::available_parallelism().map_or(1, |p| p.get())
    );
    println!(
        "| Moteur, mode | triangles | sommets | volume m³ | fermé | genre | médiane ms | max ms |"
    );
    println!("| --- | --- | --- | --- | --- | --- | --- | --- |");
    let (b, t) = mesurer(|| manifold_par_mur(&murs, &baies), 5);
    ligne("Manifold, par mur", &b, &t);
    let (b, t) = mesurer(|| manifold_ensemble(&murs, &baies), 5);
    ligne("Manifold, ensemble", &b, &t);
    let (b, t) = mesurer(|| boolmesh_par_mur(&murs, &baies).expect("boolmesh"), 5);
    ligne("boolmesh, par mur", &b, &t);
}
