//! Images et fichier de la brochure (S11.10) : chaque place d'image est calculée par le moteur de
//! `render.realistic`, gardée dans les données de l'application tant que le projet et les réglages
//! n'ont pas changé (REQ-17), puis posée dans la page. L'aperçu est le PDF d'une seule page, rendu
//! en image : il montre exactement ce qui sera imprimé.

use std::sync::Arc;

use krilla::metadata::{DateTime, Metadata};
use krilla::Document;
use plancraft_commands::file::Warning;
use plancraft_commands::{CommandError, Workspace};
use plancraft_io::underlay::{self, Kind, Raster};
use plancraft_model::{sha256_hex, Project};

use super::page::{Item, Page, Picture, Writer};
use super::visit::{Brochure, Slot, Source};
use crate::pdf::PdfError;
use crate::realistic::{picture, Background, Quality, RealisticCamera, RealisticInput};

/// À augmenter quand le moteur change ses images : les images gardées sont alors refaites.
const ENGINE: u32 = 1;
/// Pixels par millimètre de papier : essai, impression courante (150 points par pouce), grande
/// qualité (200).
const DENSITY: [f64; 3] = [3.2, 5.9, 8.0];

/// Calcule les images d'un document.
pub struct Studio<'a> {
    ws: &'a Workspace,
    doc: String,
    /// Projet dans son état après travaux.
    p: &'a Project,
    quality: Quality,
    /// Empreinte du projet, sans sa date de modification.
    stamp: String,
    /// Images calculées, et non relues.
    pub rendered: usize,
    pub warnings: Vec<Warning>,
}

impl<'a> Studio<'a> {
    pub fn new(ws: &'a Workspace, doc: &str, p: &'a Project, quality: Quality) -> Self {
        let mut v = serde_json::to_value(p).unwrap_or_default();
        if let Some(o) = v.as_object_mut() {
            for k in ["modified_at", "created_at", "name", "info", "diagnostics"] {
                o.remove(k);
            }
        }
        let stamp = sha256_hex(format!("{ENGINE}{v}").as_bytes())[..24].to_owned();
        Self {
            ws,
            doc: doc.to_owned(),
            p,
            quality,
            stamp,
            rendered: 0,
            warnings: Vec::new(),
        }
    }

    fn folder(&self) -> String {
        format!("renders/{}", self.p.id)
    }

    fn input(&self, slot: &Slot) -> Option<RealisticInput> {
        let density = DENSITY[match self.quality {
            Quality::Draft => 0,
            Quality::Standard => 1,
            Quality::High => 2,
        }];
        let px = |mm: f64| ((mm * density / 2.0).round() as u32 * 2).max(2);
        let mut input = RealisticInput {
            doc: self.doc.clone(),
            view_id: None,
            camera: None,
            level_ids: None,
            cut_height_mm: None,
            sun: None,
            lamps: false,
            surroundings: None,
            background: if slot.cutout {
                Background::Transparent
            } else {
                Background::Sky
            },
            exposure_ev: None,
            quality: self.quality,
            width_px: px(slot.size[0]),
            height_px: px(slot.size[1]),
            path: String::new(),
            watermark: false,
        };
        match &slot.source {
            Source::File(_) => return None,
            Source::View(id) => input.view_id = Some(id.clone()),
            Source::Shot { shot, level } => {
                input.camera = Some(shot.camera.clone());
                input.sun = Some(shot.sun);
                if let Some((id, cut)) = level {
                    input.level_ids = Some(vec![*id]);
                    input.cut_height_mm = Some(*cut);
                }
            }
        }
        Some(input)
    }

    /// Image d'une place : fichier donné, image gardée, ou calcul.
    fn shoot(
        &mut self,
        slot: &Slot,
        progress: &mut dyn FnMut(f32) -> Result<(), CommandError>,
    ) -> Result<Picture, CommandError> {
        let Some(input) = self.input(slot) else {
            let Source::File(p) = &slot.source else {
                unreachable!("place sans image")
            };
            return Ok(p.clone());
        };
        // Une vue enregistrée peut changer sans que son identifiant change.
        let view = match &slot.source {
            Source::View(id) => {
                let v = plancraft_commands::view3d::view3d(self.ws, &self.doc, id)
                    .map_err(|e| e.at(format!("/images/{}", slot.key)))?;
                format!("{v:?}")
            }
            _ => String::new(),
        };
        let mut settings = serde_json::to_value(&input).unwrap_or_default();
        if let Some(o) = settings.as_object_mut() {
            o.remove("doc");
        }
        let shot = &sha256_hex(format!("{settings}{view}").as_bytes())[..24];
        let key = format!("{}/{}-{shot}.img", self.folder(), self.stamp);
        if let Ok(bytes) = self.ws.env().data_read(&key) {
            if let Some(p) = load(bytes) {
                return Ok(p);
            }
        }
        let (img, warnings) = picture(&input, self.ws, Some(self.p), progress)?;
        for w in warnings {
            let known = |o: &Warning| o.code == w.code && o.params == w.params;
            if !self.warnings.iter().any(known) {
                self.warnings.push(w);
            }
        }
        self.rendered += 1;
        let mut raster = Raster {
            width: img.width,
            height: img.height,
            rgba: img.rgba,
        };
        // Un plan garde son cadre exact ; une maison ouverte est recadrée sur ce qui se voit.
        let top = matches!(input.camera, Some(RealisticCamera::Top { .. }));
        if slot.cutout && !top {
            raster = crop(&raster);
        }
        let kind = if slot.cutout { Kind::Png } else { Kind::Jpeg };
        let bytes = underlay::encode_image(&raster, kind);
        // Sans dossier de données, l'image sert seulement à ce document.
        let _ = self.ws.env().data_write(&key, &bytes);
        load(bytes).ok_or_else(|| CommandError::new("unsupported_image"))
    }

    /// Remplit les places de `pages` ; `done` reçoit la part faite, de 0 à 1.
    pub fn fill(
        &mut self,
        pages: &mut [&mut Page],
        slots: &[Slot],
        mut done: impl FnMut(f32) -> Result<(), CommandError>,
    ) -> Result<(), CommandError> {
        let total = pages
            .iter()
            .flat_map(|p| &p.items)
            .filter(|i| matches!(i, Item::Slot { .. }))
            .count()
            .max(1) as f32;
        let mut n = 0.0;
        for item in pages.iter_mut().flat_map(|p| &mut p.items) {
            let Item::Slot {
                slot,
                rect,
                focus,
                fit,
            } = item
            else {
                continue;
            };
            let picture = self.shoot(&slots[*slot], &mut |k| done((n + k) / total))?;
            n += 1.0;
            done(n / total)?;
            *item = Item::Picture {
                picture,
                rect: *rect,
                focus: *focus,
                fit: *fit,
            };
        }
        Ok(())
    }

    /// Efface les images gardées d'un état passé du projet.
    pub fn tidy(&self) {
        let env = self.ws.env();
        let current = format!("{}/{}-", self.folder(), self.stamp);
        for (key, _) in env.data_list(&self.folder()).unwrap_or_default() {
            if !key.starts_with(&current) {
                let _ = env.data_delete(&key);
            }
        }
    }
}

fn load(bytes: Vec<u8>) -> Option<Picture> {
    let (w, h) = underlay::image_size(&bytes).ok()?;
    Some(Picture {
        bytes: Arc::new(bytes),
        size: [w, h],
    })
}

/// Image d'un fichier de l'hôte, prête pour le PDF ; `None` : format refusé.
pub fn from_file(bytes: Vec<u8>) -> Option<Picture> {
    let kind = underlay::sniff(&bytes)?;
    match kind {
        Kind::Pdf => None,
        // Un JPEG passe tel quel ; le reste est décodé, pour écarter un fichier abîmé.
        Kind::Jpeg => load(bytes),
        _ => load(underlay::encode_image(
            &underlay::decode_image(&bytes).ok()?,
            Kind::Png,
        )),
    }
}

/// Recadre une image sur ses pixels visibles, à trois pixels près.
fn crop(r: &Raster) -> Raster {
    let (w, h) = (r.width as usize, r.height as usize);
    let (mut lo, mut hi) = ([w, h], [0usize, 0usize]);
    for y in 0..h {
        for x in 0..w {
            if r.rgba[(y * w + x) * 4 + 3] > 8 {
                lo = [lo[0].min(x), lo[1].min(y)];
                hi = [hi[0].max(x + 1), hi[1].max(y + 1)];
            }
        }
    }
    if lo[0] >= hi[0] {
        return Raster {
            width: r.width,
            height: r.height,
            rgba: r.rgba.clone(),
        };
    }
    let (x0, y0) = (lo[0].saturating_sub(3), lo[1].saturating_sub(3));
    let (x1, y1) = ((hi[0] + 3).min(w), (hi[1] + 3).min(h));
    let mut rgba = Vec::with_capacity((x1 - x0) * (y1 - y0) * 4);
    for y in y0..y1 {
        rgba.extend_from_slice(&r.rgba[(y * w + x0) * 4..(y * w + x1) * 4]);
    }
    Raster {
        width: (x1 - x0) as u32,
        height: (y1 - y0) as u32,
        rgba,
    }
}

/// PDF des pages, avec un signet par rubrique.
pub fn write_pdf(
    pages: &[&Page],
    bookmarks: &[(String, usize)],
    title: &str,
    lang: &str,
    now: &str,
) -> Result<Vec<u8>, PdfError> {
    let mut doc = Document::new();
    let [y, mo, d, hh, mi, ss] = crate::pdf::date_parts(now);
    doc.set_metadata(
        Metadata::new()
            .title(title.to_owned())
            .creator("PlanCraft".into())
            .producer("PlanCraft".into())
            .language(lang.to_owned())
            .creation_date(
                DateTime::new(y)
                    .month(mo as u8)
                    .day(d as u8)
                    .hour(hh as u8)
                    .minute(mi as u8)
                    .second(ss as u8),
            ),
    );
    let mut w = Writer::new()?;
    for p in pages {
        w.write(&mut doc, p)?;
    }
    if !bookmarks.is_empty() {
        let mut outline = krilla::outline::Outline::new();
        for (t, page) in bookmarks {
            outline.push_child(krilla::outline::OutlineNode::new(
                t.clone(),
                krilla::destination::XyzDestination::new(
                    *page,
                    krilla::geom::Point::from_xy(0.0, 0.0),
                ),
            ));
        }
        doc.set_outline(outline);
    }
    doc.finish().map_err(|e| PdfError(format!("{e:?}")))
}

/// Signets : première page de chaque titre.
pub fn bookmarks(b: &Brochure) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = Vec::new();
    for (i, s) in b.sheets.iter().enumerate() {
        if out.last().is_none_or(|x| x.0 != s.title) {
            out.push((s.title.clone(), i));
        }
    }
    out
}
