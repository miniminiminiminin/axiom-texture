//! What was grown, as numbers and as files.
use crate::Result;
use rayon::prelude::*;
use std::{fs::File, io::BufWriter, path::Path};

/// How many numbers of a cell are its material; what comes after them in cell.hlsl are signals of its genes.
pub(crate) const LAYERS: usize = 16;

/// What one number of a texel says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Layer {
    /// Millimetres above the bare sheet.
    Height = 0,
    /// Light it gives back, linear: red, and green and blue behind it ([`Maps::colour`] has all three).
    Red = 1,
    Roughness = 4,
    Metal = 5,
    /// How softly light spreads in it, 0 to 1.
    Soft = 6,
    /// A clear layer over it, and how rough that is.
    Coat = 7,
    CoatRoughness = 8,
    /// Short fibres that catch light from the side.
    Fuzz = 9,
    /// Along the rows of the picture 1, across them -1.
    Brushed = 10,
    /// How clear it is, of things light goes through (`clear`).
    Through = 11,
    /// Above 0.5 there is nothing.
    Hole = 12,
    /// A thin film that makes colours, nm.
    Film = 13,
    /// How many times brighter than white paper it shines by itself.
    Glow = 14,
    /// How far light goes in it from speck to speck, mm.
    Deep = 15,
}

/// All maps of a sheet, row after row from the top.
#[derive(Clone, Debug)]
pub struct Maps {
    pub size: [u32; 2],
    /// Millimetres from one texel to the next.
    pub texel: f32,
    pub(crate) layers: Vec<Vec<f32>>,
    /// Which way every texel faces: right, up the picture, and out of it.
    pub normal: Vec<[f32; 3]>,
    /// How much of the sky it sees over what stands round it, 0 to 1.
    pub open: Vec<f32>,
    /// What the genome asks for and these maps do not show, and why.
    pub left_out: Vec<String>,
}

impl Maps {
    pub fn layer(&self, of: Layer) -> &[f32] {
        &self.layers[of as usize]
    }
    /// Linear colour of a texel.
    pub fn colour(&self, texel: usize) -> [f32; 3] {
        [1, 2, 3].map(|k| self.layers[k][texel])
    }
    /// The lowest and the highest place, mm.
    pub fn heights(&self) -> [f32; 2] {
        self.layer(Layer::Height).iter().fold([f32::MAX, f32::MIN], |[a, b], h| [a.min(*h), b.max(*h)])
    }

    /// Write them into `folder` as pictures that begin with `name`, and NAME.json with what a picture cannot say. The six every renderer takes are always
    /// there; the others only where the material has some of it. The files' names are what comes back.
    pub fn save(&self, folder: &Path, name: &str) -> Result<Vec<String>> {
        std::fs::create_dir_all(folder)?;
        let [low, high] = self.heights();
        let span = (high - low).max(1e-6);
        let one = |v: f32| vec![v];
        let mut todo: Vec<(&str, png::ColorType, png::BitDepth, Vec<u8>)> = vec![
            ("colour", png::ColorType::Rgb, png::BitDepth::Eight, self.bytes(|i| self.colour(i).map(srgb).to_vec())),
            ("normal", png::ColorType::Rgb, png::BitDepth::Sixteen, self.words(|i| self.normal[i].map(|v| 0.5 + 0.5 * v).to_vec())),
            ("height", png::ColorType::Grayscale, png::BitDepth::Sixteen, self.words(|i| one((self.layers[0][i] - low) / span))),
            ("roughness", png::ColorType::Grayscale, png::BitDepth::Eight, self.bytes(|i| one(self.layer(Layer::Roughness)[i]))),
            ("metal", png::ColorType::Grayscale, png::BitDepth::Eight, self.bytes(|i| one(self.layer(Layer::Metal)[i]))),
            ("open", png::ColorType::Grayscale, png::BitDepth::Eight, self.bytes(|i| one(self.open[i]))),
        ];
        let mut scales = vec![];
        for (what, layer) in RARE {
            let v = self.layer(layer);
            let most = v.iter().fold(0f32, |a, b| a.max(*b));
            if layer == Layer::Through || most <= 0. { continue }
            // Shares are kept as they are; what has a unit fills the picture and the .json says how much white is.
            let whole = if matches!(layer, Layer::Film | Layer::Glow | Layer::Deep) { scales.push(format!("\"{what}_white\": {most}")); most } else { 1. };
            todo.push((what, png::ColorType::Grayscale, png::BitDepth::Eight, self.bytes(|i| one(v[i] / whole))));
        }
        let files = todo.par_iter().map(|(what, colour, depth, raw)| {
            let file = format!("{name}-{what}.png");
            save(&folder.join(&file), self.size, *colour, *depth, raw)?;
            Ok(file)
        }).collect::<Result<Vec<_>>>()?;
        let mut told = vec![format!("\"size\": [{}, {}]", self.size[0], self.size[1]), format!("\"texel_mm\": {}", self.texel), format!("\"height_black_mm\": {low}"), format!("\"height_white_mm\": {high}")];
        told.extend(scales);
        std::fs::write(folder.join(format!("{name}.json")), format!("{{\n  {}\n}}\n", told.join(",\n  ")))?;
        Ok(files)
    }

    fn bytes(&self, of: impl Fn(usize) -> Vec<f32> + Sync) -> Vec<u8> {
        (0..self.open.len()).into_par_iter().flat_map_iter(|i| of(i).into_iter().map(|v| (v.clamp(0., 1.) * 255.).round() as u8)).collect()
    }
    fn words(&self, of: impl Fn(usize) -> Vec<f32> + Sync) -> Vec<u8> {
        (0..self.open.len()).into_par_iter().flat_map_iter(|i| of(i).into_iter().flat_map(|v| ((v.clamp(0., 1.) * 65535.).round() as u16).to_be_bytes())).collect()
    }
}
const RARE: [(&str, Layer); 9] = [("soft", Layer::Soft), ("coat", Layer::Coat), ("coat_roughness", Layer::CoatRoughness), ("fuzz", Layer::Fuzz), ("hole", Layer::Hole), ("film", Layer::Film), ("glow", Layer::Glow), ("deep", Layer::Deep), ("through", Layer::Through)];

/// Light as a screen wants it told.
pub fn srgb(v: f32) -> f32 {
    let v = v.clamp(0., 1.);
    if v <= 0.0031308 { 12.92 * v } else { 1.055 * v.powf(1. / 2.4) - 0.055 }
}

pub(crate) fn save(path: &Path, size: [u32; 2], colour: png::ColorType, depth: png::BitDepth, raw: &[u8]) -> Result<()> {
    let mut e = png::Encoder::new(BufWriter::new(File::create(path)?), size[0], size[1]);
    e.set_color(colour);
    e.set_depth(depth);
    e.set_compression(png::Compression::Fast);
    e.write_header()?.write_image_data(raw)?;
    Ok(())
}

/// Colours in rows, 0 to 1, as a .png.
pub fn save_picture(path: &Path, size: [u32; 2], rgb: &[[f32; 3]]) -> Result<()> {
    let raw: Vec<u8> = rgb.iter().flat_map(|c| c.map(|v| (v.clamp(0., 1.) * 255.).round() as u8)).collect();
    save(path, size, png::ColorType::Rgb, png::BitDepth::Eight, &raw)
}
