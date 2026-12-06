//! Spike S00.8 : soustraire 1 000 ouvertures de 1 000 murs extrudés et vérifier un maillage fermé.
//!
//! Disposition : une grille de murs de 5 m (épaisseur 0,20 m, hauteur 2,70 m), moitié selon X,
//! moitié selon Y, qui se croisent aux nœuds. Chaque mur porte une baie en son milieu, en
//! alternance une porte (0,90 × 2,10 m, posée au sol : encoche) et une fenêtre (1,20 × 1,20 m,
//! allège 0,90 m : trou traversant, genre 1). Unités : mètres.

use manifold3d::Manifold;

pub const LONGUEUR: f64 = 5.0;
pub const EPAISSEUR: f64 = 0.20;
pub const HAUTEUR: f64 = 2.70;
pub const PORTE: [f64; 3] = [0.90, 2.10, 0.0]; // largeur, hauteur, allège
pub const FENETRE: [f64; 3] = [1.20, 1.20, 0.90];

/// Un mur et sa baie, en boîtes alignées sur les axes : (origine, dimensions).
#[derive(Clone, Copy, Debug)]
pub struct Boite {
    pub o: [f64; 3],
    pub d: [f64; 3],
}

/// Génère `n` murs (n pair) et leurs `n` baies.
pub fn cas_de_test(n: usize) -> (Vec<Boite>, Vec<Boite>) {
    let par_sens = n / 2;
    // Grille carrée : c colonnes de murs selon X par ligne.
    let c = (par_sens as f64).sqrt().ceil() as usize;
    let mut murs = Vec::with_capacity(n);
    let mut baies = Vec::with_capacity(n);
    for sens in 0..2 {
        for k in 0..par_sens {
            let (i, j) = ((k % c) as f64, (k / c) as f64);
            let e = EPAISSEUR;
            let [bl, bh, z] = if (sens + k) % 2 == 0 { PORTE } else { FENETRE };
            let (o, d, ob, db) = if sens == 0 {
                // Mur selon X, prolongé de l'épaisseur pour couvrir le nœud.
                let o = [i * LONGUEUR - e / 2.0, j * LONGUEUR - e / 2.0, 0.0];
                let ob = [i * LONGUEUR + (LONGUEUR - bl) / 2.0, o[1] - 0.05, z];
                (o, [LONGUEUR + e, e, HAUTEUR], ob, [bl, e + 0.10, bh])
            } else {
                let o = [j * LONGUEUR - e / 2.0, i * LONGUEUR - e / 2.0, 0.0];
                let ob = [o[0] - 0.05, i * LONGUEUR + (LONGUEUR - bl) / 2.0, z];
                (o, [e, LONGUEUR + e, HAUTEUR], ob, [e + 0.10, bl, bh])
            };
            murs.push(Boite { o, d });
            baies.push(Boite { o: ob, d: db });
        }
    }
    (murs, baies)
}

fn boite(b: &Boite) -> Manifold {
    Manifold::cube(b.d[0], b.d[1], b.d[2], false).translate(b.o[0], b.o[1], b.o[2])
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bilan {
    pub triangles: usize,
    pub sommets: usize,
    pub volume: f64,
    /// Tous les solides sont valides (statut Manifold sans erreur) et non vides.
    pub ferme: bool,
    /// Somme des genres (trous traversants) des solides.
    pub genre: i64,
}

/// Mode « par mur » (celui du produit) : chaque mur moins sa baie, indépendamment.
pub fn manifold_par_mur(murs: &[Boite], baies: &[Boite]) -> Bilan {
    let mut b = Bilan {
        triangles: 0,
        sommets: 0,
        volume: 0.0,
        ferme: true,
        genre: 0,
    };
    for (m, o) in murs.iter().zip(baies) {
        let r = boite(m).difference(&boite(o));
        b.ferme &= r.status().is_ok() && !r.is_empty();
        b.triangles += r.num_tri();
        b.sommets += r.num_vert();
        b.volume += r.volume();
        b.genre += i64::from(r.genus());
    }
    b
}

/// Mode « ensemble » (pire cas) : union de tous les murs puis soustraction de toutes les baies,
/// un seul maillage pour tout le niveau.
pub fn manifold_ensemble(murs: &[Boite], baies: &[Boite]) -> Bilan {
    let ms: Vec<Manifold> = murs.iter().map(boite).collect();
    let bs: Vec<Manifold> = baies.iter().map(boite).collect();
    let r = Manifold::batch_union(&ms).difference(&Manifold::batch_union(&bs));
    Bilan {
        triangles: r.num_tri(),
        sommets: r.num_vert(),
        volume: r.volume(),
        ferme: r.status().is_ok() && !r.is_empty(),
        genre: i64::from(r.genus()),
    }
}

/// Repli `boolmesh` (Rust pur), mode « par mur ».
#[cfg(feature = "natif")]
pub fn boolmesh_par_mur(murs: &[Boite], baies: &[Boite]) -> Result<Bilan, String> {
    use boolmesh::prelude::{compute_boolean, Manifold as BM, OpType};
    fn maillage(b: &Boite) -> Result<BM, String> {
        let mut p = Vec::with_capacity(24);
        for k in 0..8 {
            p.push(b.o[0] + if k & 1 != 0 { b.d[0] } else { 0.0 });
            p.push(b.o[1] + if k & 2 != 0 { b.d[1] } else { 0.0 });
            p.push(b.o[2] + if k & 4 != 0 { b.d[2] } else { 0.0 });
        }
        // 12 triangles orientés vers l'extérieur.
        let t: [usize; 36] = [
            0, 2, 1, 1, 2, 3, 4, 5, 6, 5, 7, 6, 0, 1, 4, 1, 5, 4, 2, 6, 3, 3, 6, 7, 0, 4, 2, 2, 4,
            6, 1, 3, 5, 3, 7, 5,
        ];
        BM::new(&p, &t)
    }
    // Volume par le théorème de la divergence (somme des tétraèdres signés).
    fn volume(r: &BM) -> f64 {
        r.hs.chunks(3)
            .map(|t| {
                let [a, b, c] = [r.ps[t[0].tail], r.ps[t[1].tail], r.ps[t[2].tail]];
                a.dot(b.cross(c)) / 6.0
            })
            .sum()
    }
    let mut b = Bilan {
        triangles: 0,
        sommets: 0,
        volume: 0.0,
        ferme: true,
        genre: 0,
    };
    for (m, o) in murs.iter().zip(baies) {
        let r = compute_boolean(&maillage(m)?, &maillage(o)?, OpType::Subtract)?;
        b.triangles += r.nf;
        b.sommets += r.nv;
        // Maillage fermé : chaque demi-arête a sa jumelle ; caractéristique d'Euler V - E + F.
        b.ferme &= r.nf > 0 && r.hs.iter().all(|h| h.pair().is_some());
        b.genre += 1 - (r.nv as i64 - (r.nh as i64) / 2 + r.nf as i64) / 2;
        b.volume += volume(&r);
    }
    Ok(b)
}

/// Point d'entrée wasm : lance le cas de test et renvoie le nombre de triangles, ou un nombre
/// négatif si le maillage n'est pas fermé. Le temps est mesuré côté JavaScript.
/// `mode` : 0 = par mur, 1 = ensemble.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub extern "C" fn spike_lancer(n: u32, mode: u32) -> f64 {
    let (murs, baies) = cas_de_test(n as usize);
    let b = if mode == 0 {
        manifold_par_mur(&murs, &baies)
    } else {
        manifold_ensemble(&murs, &baies)
    };
    if b.ferme {
        b.triangles as f64
    } else {
        -(b.triangles as f64) - 1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLEIN: f64 = (LONGUEUR + EPAISSEUR) * EPAISSEUR * HAUTEUR;
    /// Volume moyen d'un mur (moitié portes, moitié fenêtres).
    const VOLUME_MUR: f64 =
        PLEIN - EPAISSEUR * (PORTE[0] * PORTE[1] + FENETRE[0] * FENETRE[1]) / 2.0;

    #[test]
    fn un_mur_une_baie_ferme_et_troue() {
        let (m, o) = cas_de_test(2);
        let b = manifold_par_mur(&m, &o);
        assert!(b.ferme);
        assert_eq!(b.genre, 1, "porte = encoche, fenêtre = trou traversant");
        assert!((b.volume - 2.0 * VOLUME_MUR).abs() < 1e-9, "{}", b.volume);
    }

    #[test]
    fn req01_mille_murs_mille_baies_par_mur() {
        let (m, o) = cas_de_test(1000);
        assert_eq!((m.len(), o.len()), (1000, 1000));
        let b = manifold_par_mur(&m, &o);
        assert!(b.ferme);
        assert_eq!(b.genre, 500, "500 fenêtres traversantes");
        assert!((b.volume - 1000.0 * VOLUME_MUR).abs() < 1e-6);
    }

    #[test]
    fn req01_mille_murs_mille_baies_ensemble() {
        let (m, o) = cas_de_test(1000);
        let b = manifold_ensemble(&m, &o);
        assert!(b.ferme, "maillage d'ensemble non fermé");
        assert!(b.triangles > 0);
    }

    #[cfg(feature = "natif")]
    #[test]
    fn repli_boolmesh_meme_resultat() {
        let (m, o) = cas_de_test(20);
        let a = manifold_par_mur(&m, &o);
        let b = boolmesh_par_mur(&m, &o).unwrap();
        assert!(b.ferme);
        assert_eq!(b.genre, a.genre);
        assert!(
            (b.volume - a.volume).abs() < 1e-6,
            "{} / {}",
            b.volume,
            a.volume
        );
    }
}
