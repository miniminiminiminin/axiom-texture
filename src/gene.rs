//! Genomes: genes/*.gene read into rows the card expresses one after another (cell.hlsl). One gene a line, in plain words; a genome can
//! begin as another (`from`), take in a whole pool of genes others use too (`with`), and any gene can be turned up or down by its name.
use std::{collections::BTreeMap, fs, path::PathBuf};

include!(concat!(env!("OUT_DIR"), "/library.rs")); // LIBRARY: every genes/*.gene by its name, put in by build.rs

/// Where genomes are looked for by name: a folder of `.gene` files, the library that came with this crate, or the one before the other.
#[derive(Clone, Debug, Default)]
pub struct Library {
    folder: Option<PathBuf>,
    built_in: bool,
}
impl Library {
    /// The genomes of this crate.
    pub fn built_in() -> Library {
        Library { folder: None, built_in: true }
    }
    /// Only what lies in `folder`.
    pub fn folder(folder: impl Into<PathBuf>) -> Library {
        Library { folder: Some(folder.into()), built_in: false }
    }
    /// What lies in `folder` first, and the genomes of this crate behind it.
    pub fn over_built_in(folder: impl Into<PathBuf>) -> Library {
        Library { folder: Some(folder.into()), built_in: true }
    }
    /// All names there are, sorted.
    pub fn names(&self) -> Vec<String> {
        let own = self.folder.iter().filter_map(|d| fs::read_dir(d).ok()).flatten().flatten().map(|f| f.path());
        let mut all: Vec<String> = own.filter(|p| p.extension().is_some_and(|e| e == "gene")).filter_map(|p| Some(p.file_stem()?.to_str()?.to_string())).collect();
        if self.built_in { all.extend(LIBRARY.iter().map(|l| l.0.to_string())) }
        all.sort();
        all.dedup();
        all
    }
    /// The text of one genome.
    pub fn text(&self, name: &str) -> Option<String> {
        // A name is a name, not a way to some other file.
        if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-') { return None }
        let own = self.folder.as_ref().and_then(|d| fs::read_to_string(d.join(format!("{name}.gene"))).ok());
        own.or_else(|| LIBRARY.iter().find(|l| self.built_in && l.0 == name).map(|l| l.1.to_string()))
    }
}

/// cell.hlsl's Gene, word for word.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub grid: [u32; 4],
    pub what: [u32; 4],
    pub slots: [i32; 4],
    pub size: [f32; 4],
    pub a: [f32; 4],
    pub b: [f32; 4],
    pub c: [f32; 4],
    pub e: [f32; 4],
    pub curve: [f32; 4],
    pub warp: [f32; 4],
    pub when: [[f32; 4]; 3],
    pub dye: [f32; 4],
    pub dye2: [f32; 4],
    pub body: [f32; 4],
    pub skin: [f32; 4],
    pub more: [f32; 4],
    pub low: [f32; 4],
    pub high: [f32; 4],
    pub mm: [f32; 4],
    pub rise: [f32; 4],
    pub mesh: [u32; 4],
    pub from: [f32; 4],
    pub ripple: [f32; 4],
    pub rare: [f32; 4],
    pub tend: [f32; 4],
    pub bed: [f32; 4],
}
const LEFT: f32 = -99.; // a property the gene leaves alone
impl Default for Row {
    fn default() -> Row {
        let o = [0.; 4];
        Row {
            grid: [0; 4], what: [0; 4], slots: [-1; 4], size: [10., 10., 10., 4.], a: [0.5, 1., 0., 1.], b: [0.1, 0., 0.4, 0.], c: [2., 2., 1., 0.], e: [0., 0.5, 0., -1.], curve: [0., 0., 1., 1.], warp: o,
            when: [[-1., 0., 1., 0.]; 3], dye: o, dye2: o, body: [LEFT; 4], skin: [LEFT; 4], more: [LEFT, LEFT, LEFT, 10.], low: o, high: o, mm: o, rise: o, mesh: [0; 4], from: o, ripple: o, rare: [LEFT, LEFT, LEFT, 0.], tend: [-1., 1., -1., 0.], bed: o,
        }
    }
}

pub const NOISE: u32 = 1;
pub const BLUR: u32 = 8;
pub const STANDS: u32 = 9;
pub const SPREAD: u32 = 11;
pub const SOW: u32 = 12;
pub const GROW: u32 = 13; // automaton.hlsl: cells that settle it among themselves
pub const OUTLINE: u32 = 15; // width in millimetres along a previously grown signal

#[derive(Clone, Debug)]
pub struct Gene {
    pub name: String,
    pub row: Row,
    pub bears: Option<(String, u32)>, // the genome of what stands on it here, and in how many shapes
    reads: [Option<String>; 8], // the signal it works on, the one it goes through, its three promoters, the one that picks its colour, and for what grows the one that widens it and the one it runs along
}

/// Extra conditions on open water. Zero depth selects the deep-water limit.
#[derive(Clone, Copy, Debug, Default)]
pub struct Flow {
    pub depth_m: f32,
    pub velocity_xz: [f32; 2],
    pub rain: f32, // impacts per square metre per second
}

/// Object-space relief evaluated at the ray hit, independent of the atlas pitch.
#[derive(Clone, Copy, Debug)]
pub struct Relief {
    pub profile: u32, // 1: pits, 2: facets, 3: fibres (surface_detail.hlsl)
    pub mm: f32,
    pub slope: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Genome {
    pub name: String,
    pub form: String, // the body it is shown on when no other is asked for
    pub clear: Option<[f32; 5]>, // light goes through it: its index, what a metre of it takes, and how far it parts blue from red
    pub hair: Option<[f32; 5]>, // it is strands: brown and red pigment, how rough, 1 if it takes the colour of the place it stands on, and how much of its pigment the sun has taken at the tips
    pub waves: Option<[f32; 3]>, // its top is open water: metres a second of wind, which way it blows (radians), how much it comes in gusts
    pub flow: Flow,
    pub relief: Option<Relief>,
    pub ground: Row,
    pub genes: Vec<Gene>,
    young: bool, // `without aged`
    gone: Vec<String>, // what `without` took out, also of what every genome gets
}

/// Signals that are there before any gene: the shape's own, and the state of the cell.
fn born(name: &str) -> Option<i32> {
    Some(match name {
        "height" => 0, "red" => 1, "film" => 13, "glow" => 14, "rough" => 4, "metal" => 5, "soft" => 6, "coat" => 7, "fuzz" => 9,
        "up" => 64, "edge" => 65, "x" => 66, "y" => 67, "z" => 68, "rim" => 69, "axis" => 70, "across" => 71, "along" => 72, "off" => 73,
        _ => return None,
    })
}

/// A colour as a screen shows it, #rrggbb, into light.
pub fn colour(w: &str) -> Option<[f32; 3]> {
    let v = u32::from_str_radix(w.strip_prefix('#').filter(|w| w.len() == 6)?, 16).ok()?;
    Some([16, 8, 0].map(|s| { let c = (v >> s & 255) as f32 / 255.; if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) } }))
}

struct Words<'a> {
    all: Vec<&'a str>,
    at: usize,
}
impl Words<'_> {
    fn next(&mut self) -> Result<&str, String> {
        self.at += 1;
        self.all.get(self.at - 1).copied().ok_or(format!("`{}` needs something after it", self.all.last().unwrap_or(&"")))
    }
    fn number(&mut self) -> Result<f32, String> {
        let w = self.next()?;
        w.parse().map_err(|_| format!("`{w}` is not a number"))
    }
    fn bounded(&mut self, name: &str, lo: f32, hi: f32) -> Result<f32, String> {
        let v = self.number()?;
        if (lo..=hi).contains(&v) { Ok(v) } else { Err(format!("{name} must be between {lo} and {hi}")) }
    }
    /// Up to `n` numbers, as many as there are.
    fn numbers(&mut self, n: usize) -> Vec<f32> {
        let found: Vec<f32> = self.all[self.at.min(self.all.len())..].iter().take(n).map_while(|w| w.parse().ok()).collect();
        self.at += found.len();
        found
    }
    fn colour(&mut self) -> Result<[f32; 3], String> {
        let w = self.next()?;
        colour(w).ok_or(format!("`{w}` is not a colour like #a0522d"))
    }
}

/// What it makes: the words a gene's end and `ground` share. False if the word is none of them.
fn product(row: &mut Row, word: &str, w: &mut Words) -> Result<bool, String> {
    match word {
        "colour" | "stain" => {
            let c = w.colour()?;
            row.dye = [c[0], c[1], c[2], if word == "colour" { 1. } else { 2. }];
            row.dye2 = row.dye;
        }
        "to" => { let c = w.colour()?; row.dye2 = [c[0], c[1], c[2], 0.] }
        "height" => row.body[0] = w.number()?,
        "rough" => row.body[1] = w.number()?,
        "metal" => row.body[2] = w.number()?,
        "soft" => row.body[3] = w.number()?,
        "coat" => row.skin[0] = w.number()?,
        "coat_rough" => row.skin[1] = w.number()?,
        "fuzz" => row.skin[2] = w.number()?,
        "brushed" => row.skin[3] = w.number()?,
        "through" => row.more[0] = w.number()?,
        "film" => row.rare[0] = w.number()?,
        "glow" => row.rare[1] = w.number()?,
        "deep" => row.rare[2] = w.number()?,
        "hole" => row.more[1] = w.number()?,
        "level" => row.more[2] = w.number()?,
        _ => return Ok(false),
    }
    Ok(true)
}

fn gene(line: &[&str]) -> Result<Gene, String> {
    let mut w = Words { all: line.to_vec(), at: 0 };
    let (name, process) = (w.next()?.to_string(), w.next()?.to_string());
    let mut g = Gene { name, row: Row::default(), bears: None, reads: Default::default() };
    let row = &mut g.row;
    row.what[0] = match process.as_str() {
        "fill" => 0, "noise" => NOISE, "cells" => 2, "rings" | "layers" | "wave" => 3, "weave" => 4, "strokes" => 5, "split" => 6, "is" => 7, "blur" => BLUR, "stands" => STANDS, "run" => 10, "spread" => SPREAD, "grow" => GROW, "bloom" => 14,
        "outline" => OUTLINE,
        other => return Err(format!("no process `{other}`; there are fill, noise, cells, rings, layers, wave, weave, strokes, split, is, blur, stands, run, spread, grow, bloom and outline")),
    };
    row.what[2] = matches!(process.as_str(), "weave" | "strokes") as u32;       // drawn on the sheet, others in the solid
    if matches!(process.as_str(), "is" | "blur" | "stands" | "run" | "spread" | "outline") {
        g.reads[0] = Some(w.next()?.to_string());
    }
    if matches!(process.as_str(), "cells" | "strokes") {
        (row.size[3], row.c[0]) = (1., 0.8);                                    // broken once, and its marks in crowds
    }
    if process == "bloom" { (row.what[2], row.a) = (0, [0.5, 8., 0., 1.]) }
    if process == "grow" {
        (row.a, row.b[2], row.bed[3]) = ([0.5, 1., 0.35, 1.], 0.25, 60.);     // no two as large, their way a little loose, and so many turns
        (row.size[3], row.c) = (1., [0., 1., 1., 0.]);                          // one generation: the first, all of it, and none after it
        row.what[1] = u32::MAX;
    }
    match process.as_str() {
        "layers" => row.what[1] = 1,
        "wave" => row.what[1] = 2,
        _ => {}
    }
    let size = w.numbers(3);
    if process == "outline" && (size.len() != 2 || !size[0].is_finite() || !size[1].is_finite() || size[1] <= 0.) {
        return Err("`outline SIGNAL LEVEL WIDTH` needs a finite level and a positive width in mm".into());
    }
    if let Some(&x) = size.first() {
        row.size = [x, size.get(1).copied().unwrap_or(x), size.get(2).or(size.get(1)).copied().unwrap_or(x), row.size[3]];
    } else if !matches!(process.as_str(), "fill" | "is") {
        return Err(format!("`{process}` needs a size in millimetres"));
    }
    let mut asked = 0;
    while w.at < w.all.len() {
        let word = w.next()?.to_string();
        match word.as_str() {
            // The same displacement field can carry several different layers of a finish.
            "deflect" if matches!(row.what[0], 1..=6 | 14) => {
                if g.reads[6].is_some() { return Err("one `deflect` per pattern".into()); }
                g.reads[6] = Some(w.next()?.to_string());
                let d = w.numbers(3);
                if d.len() != 3 || !d.iter().all(|x| x.is_finite()) {
                    return Err("`deflect SIGNAL X Y Z` needs three offsets in mm".into());
                }
                row.tend[1..].copy_from_slice(&d);
            }
            // what grows by itself: its own words, and none of those that only draw
            "lines" | "spots" | "net" | "cracks" | "furrows" if process == "grow" => row.what[1] = ["lines", "spots", "net", "cracks", "furrows"].iter().position(|s| *s == word).unwrap() as u32,
            "turns" if process == "grow" => row.bed[3] = w.number()?.clamp(0., 2000.),
            "near" | "avoid" if matches!(process.as_str(), "grow" | "noise" | "cells" | "rings" | "layers" | "wave" | "weave" | "strokes" | "split") => {
                if g.reads[0].is_some() { return Err("a pattern can keep `near` or `avoid` one signal; make one of the two first".into()) }
                g.reads[0] = Some(w.next()?.to_string());
                row.bed[2] = w.numbers(1).first().copied().unwrap_or(1.) * if word == "near" { 0.3 } else { -0.3 };
            }
            "wider" if process == "grow" => { g.reads[6] = Some(w.next()?.to_string()); row.tend[1] = w.number()?.clamp(0.1, 10.) }
            "along" | "across" if process == "grow" => { g.reads[7] = Some(w.next()?.to_string()); row.tend[3] = (word == "across") as u32 as f32 }
            "share" | "bend" | "sway" | "over" | "gather" | "twist" | "ragged" | "ridge" | "solid" | "flat" | "folded" | "fan" | "coil" | "warp" | "tilt" | "at"
            | "dome" | "border" | "number" | "facet" | "scoop" | "plane" if process == "grow" => return Err(format!("`grow` draws nothing, so it knows no `{word}`; it knows lines, spots, net, furrows, cracks, oct, gain, wide, way, loose, vary, jitter, turns, near, avoid, wider, along, across, seed")),
            "oct" if process == "grow" => row.size[3] = w.number()?.round().clamp(1., 8.),
            // the pattern
            "oct" => row.size[3] = w.number()?,
            "gain" => row.a[0] = w.number()?,
            "jitter" => row.a[1] = w.number()?,
            "vary" => row.a[2] = w.number()?,
            "petals" if process == "bloom" => { let n = w.numbers(2); row.a[1] = *n.first().ok_or("`petals` needs how many")?; row.a[2] = n.get(1).copied().unwrap_or(0.3) }
            "share" => row.a[3] = w.number()?,
            "wide" => row.b[0] = w.number()?,
            "way" => { row.b[1] = w.number()?.to_radians(); if process == "run" { row.what[1] = 1 } }
            "loose" => row.b[2] = w.number()?,
            "bend" | "sway" => row.b[3] = w.number()?,
            "over" => { let n = w.numbers(4); n.iter().enumerate().for_each(|(i, v)| row.c[i] = *v) }
            "deep" if process == "split" => row.c[0] = w.number()?,
            "gather" => row.c[0] = w.number()?,
            "steps" => { let n = w.numbers(2); (row.ripple[1], row.ripple[2]) = (*n.first().ok_or("`steps` needs how many")?, n.get(1).copied().unwrap_or(0.)) }
            "twist" => row.e[0] = w.number()?,
            "ragged" => row.e[1] = w.number()?,
            "ridge" => row.e[2] = w.number()?,
            "dome" | "border" | "number" | "facet" | "scoop" | "plane" => row.what[1] = ["dome", "border", "number", "facet", "scoop", "plane"].iter().position(|s| *s == word).unwrap() as u32,
            "solid" => row.what[2] = 0,
            "flat" => row.what[2] = 1,
            "folded" => row.what[2] = 4,
            "fan" => { row.what[2] = 3; row.more[3] = w.number()? }
            "coil" => { row.what[2] = 2; row.more[3] = w.number()? }
            "seed" => row.what[3] = w.number()? as u32,
            "warp" => { row.warp[0] = w.number()?; row.warp[1] = w.number()? }
            "tilt" => { let n = w.numbers(2); row.warp[2] = n[0].to_radians(); row.warp[3] = n.get(1).copied().unwrap_or(0.).to_radians() }
            "at" => { let n = w.numbers(3); n.iter().enumerate().for_each(|(i, v)| row.from[i] = *v) }
            "through" if process == "spread" && g.reads[1].is_none() && w.all.get(w.at).is_some_and(|n| n.parse::<f32>().is_err()) => g.reads[1] = Some(w.next()?.to_string()),
            // the promoter
            "curve" | "ramp" => { row.curve[0] = w.number()?; row.curve[1] = w.number()?; row.from[3] = (word == "ramp") as u32 as f32 }
            "waves" => row.ripple[0] = w.number()?,
            "each" => row.ripple[3] = w.number()?,
            "power" => row.curve[3] = w.number()?,
            "much" => row.curve[2] = w.number()?,
            "when" => {
                if asked == 3 {
                    return Err("a gene can have three `when`; make a signal of some of them first".into());
                }
                g.reads[2 + asked] = Some(w.next()?.to_string());
                let to = w.numbers(2);
                row.when[asked] = [0., to.first().copied().unwrap_or(0.), to.get(1).copied().unwrap_or(1.), 0.];
                asked += 1;
            }
            // the product
            "by" => { let n = w.next()?.to_string(); 
                // Some patterns say where (a spot, a growth), others say which (a cloud, a ring): the first dye only what they cover.
                let spots = matches!(row.what[0], 0 | 5 | 7..) || row.what[0] == 2 && row.what[1] == 0;
                if n == "piece" || n.strip_suffix(".piece") == Some(&g.name) { row.e[3] = if spots { -2. } else { -4. } } else if n == g.name { row.e[3] = if spots { -5. } else { -3. } } else { g.reads[5] = Some(n) }
            }
            other => if !product(row, other, &mut w)? {
                return Err(format!("no word `{other}`"));
            },
        }
    }
    if row.what[1] == u32::MAX {
        return Err("`grow` needs to know what: lines, spots, net, furrows or cracks".into());
    }
    if process == "grow" && row.what[1] != 3 && !line.contains(&"turns") {
        row.bed[3] = 36.;                                                       // what settles is done sooner than what dries and tears
    }
    if process == "grow" && line.contains(&"wide") != (row.what[1] == 3) {
        return Err("cracks, and only they, have to be told how `wide` they are".into());
    }
    if process == "grow" && row.size[3] > 1. && row.e[3] == -2. {
        return Err("a pattern of several generations is not one lot of pieces: colour `by piece` in a gene that grows one".into());
    }
    // Nothing in the world has the soft rim of a cloud: where a colour or a gloss ends, it ends in grains. Relief and thin films stay smooth.
    let plain = Row::default();
    if process == "noise" && !line.contains(&"ragged") {
        let dyes = row.dye[3] > 0. || row.body[1..] != plain.body[1..] || row.skin != plain.skin;
        row.e[1] = if dyes && row.e[2] == 0. && row.size[3] > 2. && row.body[0] == LEFT && row.rare == plain.rare { 0.5 } else { 0. };
    }
    // Two colours and nothing to pick between them: the pattern itself does.
    if row.dye[3] > 0. && row.dye2[..3] != row.dye[..3] && row.e[3] == -1. && g.reads[5].is_none() {
        return Err("a colour `to` another needs `by piece` or `by SIGNAL`".into());
    }
    Ok(g)
}

/// `bears GENOME every MM size A B ...`: things of another genome that stand on this one, as moss on a stone and lint on wool.
fn bears(line: &[&str]) -> Result<Gene, String> {
    let mut w = Words { all: line.to_vec(), at: 0 };
    let what = w.next()?.to_string();
    let mut g = Gene { name: format!("{what}s"), row: Row { what: [SOW, 0, 0, 0], ..Row::default() }, bears: None, reads: Default::default() };
    let (row, mut kinds, mut asked) = (&mut g.row, 4, 0);
    (row.size, row.a, row.b, row.c, row.e, row.body) = ([2., 0., 0., 0.], [0.8, 1.2, 0., 1.], [0., 0., 0.35, 0.], [0.; 4], [1., 0., 0., -1.], [0.; 4]);
    while w.at < w.all.len() {
        match w.next()?.to_string().as_str() {
            "every" => row.size[0] = w.number()?,
            "size" => { let n = w.numbers(2); row.a[0] = *n.first().ok_or("`size` needs a number")?; row.a[1] = n.get(1).copied().unwrap_or(n[0]) }
            "few" => row.e[0] = w.number()?,
            "lean" => row.b[2] = w.number()?.to_radians().tan(),
            "lay" => row.c[1] = w.number()?.to_radians(),
            "way" => row.b[1] = w.number()?.to_radians(),
            "climb" => row.e[1] = w.number()?,
            "sink" => row.body[0] = w.number()?,
            "share" | "much" => row.curve[2] = w.number()?,
            "kinds" => kinds = w.number()? as u32,
            "order" => row.size[1] = w.number()?,       // its kinds one after another over so many mm, not by chance
            "crowd" => row.c[2] = w.number()?,          // small ones come as much closer together as they are smaller; from this size up
            "seed" => row.what[3] = w.number()? as u32,
            "called" => g.name = w.next()?.to_string(),
            "when" => {
                if asked == 3 {
                    return Err("three `when` at most; make a signal of some of them first".into());
                }
                g.reads[2 + asked] = Some(w.next()?.to_string());
                let to = w.numbers(2);
                row.when[asked] = [0., to.first().copied().unwrap_or(0.), to.get(1).copied().unwrap_or(1.), 0.];
                asked += 1;
            }
            other => return Err(format!("`bears` knows no word `{other}`")),
        }
    }
    g.bears = Some((what, kinds));
    Ok(g)
}

impl Genome {
    /// `name`, then genes and pools by how much they are expressed: "rust crust=0.4 dust=0.6".
    pub fn read(library: &Library, asked: &str) -> Result<Genome, String> {
        let mut words = asked.split_whitespace();
        let mut g = Genome::open(library, words.next().ok_or("no genome named")?, 0)?;
        for w in words {
            let (name, much) = w.split_once('=').ok_or(format!("`{w}`: a dial is NAME=NUMBER"))?;
            let much: f32 = much.parse().map_err(|_| format!("`{w}`: a dial is NAME=NUMBER"))?;
            g.dial(library, name, much, 0)?;
        }
        // What befalls every surface comes after what it is made of, and what stands on it last of all.
        if !g.young && g.clear.is_none() && !g.genes.iter().any(|k| k.name.starts_with("aged.")) && library.text("aged").is_some() {
            g.dial(library, "aged", 1., 0)?;
            let gone = std::mem::take(&mut g.gone);
            g.genes.retain(|k| !gone.contains(&k.name));
        }
        g.genes.sort_by_key(|k| k.bears.is_some());
        g.settle()?;
        Ok(g)
    }

    /// Lay one more gene over all the others, everywhere alike, told by what it makes: "rough .9 colour #aa2200".
    pub fn paint(&mut self, product: &str) -> Result<(), String> {
        let mut g = gene(&["paint", "fill"].into_iter().chain(product.split_whitespace()).collect::<Vec<_>>()).map_err(|e| format!("paint: {e}"))?;
        g.row.what[3] = 1;
        let last = self.genes.iter().position(|k| k.bears.is_some()).unwrap_or(self.genes.len());
        self.genes.insert(last, g);
        Ok(())
    }

    fn open(library: &Library, name: &str, deep: u32) -> Result<Genome, String> {
        let text = library.text(name).ok_or_else(|| format!("no genome `{name}`"))?;
        if deep > 8 {
            return Err(format!("{name} begins as itself"));
        }
        let mut g = Genome { name: name.into(), ..Default::default() };
        let ground = &mut g.ground;
        (ground.dye, ground.body, ground.skin, ground.more, ground.rare) = ([0.4, 0.4, 0.4, 1.], [0., 0.6, 0., 0.3], [0.; 4], [0., 0., LEFT, 0.], [0.; 4]);
        ground.skin[1] = 0.1;
        // A line that is set in goes on with the one before it.
        let mut lines: Vec<(usize, String)> = vec![];
        for (n, l) in text.lines().enumerate() {
            let l = l.split_whitespace().take_while(|w| *w == "#" || !w.starts_with('#') || colour(w).is_some()).take_while(|w| *w != "#").collect::<Vec<_>>().join(" ");
            match lines.last_mut() {
                _ if l.is_empty() => {}
                Some(last) if text.lines().nth(n).unwrap().starts_with(char::is_whitespace) => last.1 = format!("{} {l}", last.1),
                _ => lines.push((n + 1, l)),
            }
        }
        for (n, l) in &lines {
            let words: Vec<&str> = l.split_whitespace().collect();
            let done: Result<(), String> = (|| {
                match (words[0], &words[1..]) {
                    ("from", [other]) => g = Genome { name: name.into(), ..Genome::open(library, other, deep + 1)? },
                    ("form", rest) => g.form = rest.join(" "),
                    ("clear", rest) => {
                        let mut v: Vec<f32> = rest.iter().filter_map(|w| w.parse().ok()).collect();
                        if v.len() == 4 { v.push(0.) }
                        g.clear = Some(v.try_into().map_err(|_| "`clear` needs an index and what a metre takes of red, green and blue")?);
                        g.ground.more[0] = 1.; // `through` says how clear it is from place to place
                    }
                    ("waves", rest) => {
                        let mut w = Words { all: rest.to_vec(), at: 0 };
                        let wind = w.bounded("wind (m/s)", 0., 25.)?;
                        let (mut way, mut gusts, mut flow) = (20_f32, 0.8, Flow::default());
                        while w.at < rest.len() {
                            match w.next()? {
                                "way" => way = w.bounded("way (degrees)", -36000., 36000.)?,
                                "gusts" => gusts = w.bounded("gusts", 0., 1.)?,
                                "depth" => flow.depth_m = w.bounded("depth (mm)", 1., 1e7)? * 0.001,
                                "flow" => flow.velocity_xz = [w.bounded("flow x (m/s)", -50., 50.)?, w.bounded("flow z (m/s)", -50., 50.)?],
                                "rain" => flow.rain = w.bounded("rain (drops/m²/s)", 0., 40.)?,
                                k => return Err(format!("unknown waves option `{k}`")),
                            }
                        }
                        g.waves = Some([wind, way.to_radians(), gusts]);
                        g.flow = flow;
                    }
                    ("relief", rest) => {
                        let mut w = Words { all: rest.to_vec(), at: 0 };
                        let profile = match w.next()? {
                            "pits" => 1, "facets" => 2, "fibres" => 3,
                            _ => return Err("relief needs pits, facets or fibres".into()),
                        };
                        let mm = w.bounded("relief width (mm)", 0.01, 100.)?;
                        let slope = w.bounded("relief slope", 0., 0.5)?;
                        if w.at != rest.len() { return Err("relief takes a profile, width (mm) and slope".into()) }
                        g.relief = Some(Relief { profile, mm, slope });
                    }
                    ("hair", rest) => {
                        let after = |k: &str, d: f32| rest.iter().position(|w| *w == k).and_then(|i| rest.get(i + 1)).and_then(|v| v.parse().ok()).unwrap_or(d);
                        g.hair = Some([after("brown", 0.), after("red", 0.), after("rough", 0.3), rest.contains(&"own") as u32 as f32, after("tips", 0.)]);
                    }
                    ("ground", rest) => {
                        let mut w = Words { all: rest.to_vec(), at: 0 };
                        while w.at < w.all.len() {
                            let word = w.next()?.to_string();
                            if !product(&mut g.ground, &word, &mut w)? {
                                return Err(format!("no word `{word}`"));
                            }
                        }
                    }
                    ("with", [pool]) => g.dial(library, pool, 1., deep)?,
                    ("with", [pool, much]) => g.dial(library, pool, much.parse().map_err(|_| "`with` takes a pool and a number")?, deep)?,
                    ("without", ["aged"]) => g.young = true,
                    ("without", [gone]) => { g.genes.retain(|k| k.name != *gone); g.gone.push(gone.to_string()) }
                    ("gene" | "bears", rest) => {
                        let mut made = if words[0] == "gene" { gene(rest)? } else { bears(rest)? };
                        if made.row.what[3] == 0 {
                            made.row.what[3] = made.name.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32)) % 60000 + 1;
                        }
                        match g.genes.iter_mut().find(|k| k.name == made.name) {
                            Some(old) => *old = made,
                            None => g.genes.push(made),
                        }
                    }
                    _ => return Err(format!("a line begins with from, form, clear, waves, relief, hair, ground, with, without, gene or bears, not `{}`", words[0])),
                }
                Ok(())
            })();
            done.map_err(|e| format!("{name}.gene:{n}: {e}"))?;
        }
        if (g.relief.is_some() && g.waves.is_some()) || ((g.relief.is_some() || g.waves.is_some()) && (g.clear.is_some() || g.hair.is_some())) {
            return Err(format!("{name}.gene: clear, waves, relief and hair need separate surfaces"));
        }
        Ok(g)
    }

    /// Turn a gene or a pool to `much`; a pool that is not there yet is taken in.
    fn dial(&mut self, library: &Library, name: &str, much: f32, deep: u32) -> Result<(), String> {
        let within = format!("{name}.");
        let mut found = false;
        for g in self.genes.iter_mut().filter(|g| g.name == name || g.name.starts_with(&within)) {
            g.row.curve[2] *= much;
            found = true;
        }
        if found {
            return Ok(());
        }
        let pool = Genome::open(library, name, deep + 1)?;
        let own: Vec<String> = pool.genes.iter().map(|g| g.name.clone()).collect();
        for mut g in pool.genes {
            g.row.curve[2] *= much;
            g.name = within.clone() + &g.name;
            for r in g.reads.iter_mut().flatten() {
                if own.iter().any(|o| r == o || r.strip_suffix(".piece") == Some(o)) {
                    *r = within.clone() + r;
                }
            }
            self.genes.push(g);
        }
        Ok(())
    }

    /// Give every signal that is read later a place on the card, and free it after its last reader.
    fn settle(&mut self) -> Result<(), String> {
        // A cell number is an identity. Averaging it before applying the readers'
        // thresholds would turn every small grain into the same material. Pass its
        // scale to eligible readers and filter their coverage instead (cell.hlsl).
        let mut grain = BTreeMap::new();
        for (i, g) in self.genes.iter().enumerate() {
            let r = &g.row;
            if r.what[..2] == [2, 2] && r.size[3] == 1. && r.curve[0] == r.curve[1] &&
                r.curve[3] == 1. && r.ripple[..2] == [0., 0.] && g.reads[..5].iter().all(Option::is_none) {
                grain.insert(g.name.clone(), (i, r.size[0].min(r.size[1]).min(r.size[2])));
            }
        }
        for g in &self.genes {
            for (k, name) in g.reads.iter().enumerate().filter_map(|(k, n)| n.as_ref().map(|n| (k, n))) {
                let r = &g.row;
                if k != 0 || r.what[0] != 7 || r.ripple[..2] != [0., 0.] || r.curve[3] != 1. ||
                    r.curve[..2].iter().any(|v| !(0. ..=1.).contains(v)) {
                    grain.remove(name);
                }
            }
        }
        for &(i, pitch) in grain.values() {
            self.genes[i].row.bed[3] = pitch;
        }
        for g in &mut self.genes {
            if g.row.what[0] == 7 {
                g.row.bed[3] = g.reads[0].as_ref().and_then(|name| grain.get(name)).map_or(0., |&(_, pitch)| pitch);
            }
        }
        let mut last: BTreeMap<String, usize> = BTreeMap::new();
        for (i, g) in self.genes.iter().enumerate() {
            g.reads.iter().flatten().for_each(|r| { last.insert(r.clone(), i); });
        }
        let mut free: Vec<i32> = (18..36).rev().collect();
        let mut held: BTreeMap<String, i32> = BTreeMap::new(); // in order: the same genome read twice gets the same places, and what grew from it is known again
        for i in 0..self.genes.len() {
            let g = &self.genes[i];
            let mut found = [-1; 8];
            for (k, r) in g.reads.iter().enumerate() {
                if let Some(r) = r {
                    if self.genes[..i].iter().any(|b| b.row.what[0] == GROW && b.row.size[3] > 1. && r.strip_suffix(".piece") == Some(&b.name)) {
                        return Err(format!("{}: gene `{}` reads `{r}`, but a pattern of several generations is not one lot of pieces", self.name, g.name));
                    }
                    found[k] = held.get(r).copied().or(born(r)).ok_or(format!("{}: gene `{}` reads `{r}`, which no gene before it makes", self.name, g.name))?;
                }
            }
            let (name, several) = (g.name.clone(), g.row.what[0] == GROW && g.row.size[3] > 1.);
            // A contour still needs its neighbours' unmodified signal while it writes its own.
            let neighbours = g.row.what[0] == OUTLINE;
            if neighbours && (0..18).contains(&found[0]) {
                return Err(format!("{}: outline a named signal, copy the live channel with `is` first", g.name));
            }
            let mut ended = vec![];
            held.retain(|r, s| { let on = last.get(r).is_some_and(|l| *l > i); if !on { if several || neighbours && *s == found[0] { ended.push(*s) } else { free.push(*s) } } on });
            let mut place = |r: String| -> Result<i32, String> {
                // Generations add up in the place of their signal, read or not.
                if last.get(&r).is_none_or(|l| *l <= i) && !(several && r == name) {
                    return Ok(-1);
                }
                let s = free.pop().ok_or(format!("{}: too many signals at once", self.name))?;
                held.insert(r, s);
                Ok(s)
            };
            let slots = [place(name.clone())?, place(format!("{name}.piece"))?, found[0], found[1]];
            if several && last.get(&name).is_none_or(|l| *l <= i) {
                held.remove(&name);
                ended.push(slots[0]);
            }
            free.extend(ended);
            let row = &mut self.genes[i].row;
            row.slots = slots;
            (0..3).for_each(|k| row.when[k][0] = found[2 + k] as f32);
            if found[5] >= 0 {
                row.e[3] = found[5] as f32;
            }
            row.tend[0] = found[6] as f32;
            if row.what[0] == GROW || found[6] < 0 { row.tend[2] = found[7] as f32; }
        }
        Ok(())
    }

    pub fn holed(&self) -> bool {
        self.genes.iter().any(|g| g.row.more[1] > 0.)
    }
}

#[cfg(test)]
mod test {
    use super::*;

    fn folder(files: &[(&str, &str)]) -> PathBuf {
        let d = std::env::temp_dir().join(format!("axiom-texture-{}-{}", std::process::id(), files[0].0));
        fs::create_dir_all(&d).unwrap();
        files.iter().for_each(|(n, t)| fs::write(d.join(format!("{n}.gene")), t).unwrap());
        d
    }

    #[test]
    fn surface_details_have_physical_units_and_reject_bad_inputs() {
        let d = folder(&[
            ("stream", "waves 2 way 90 gusts 0 depth 125 flow -0.3 0.1 rain 12"),
            ("pond", "waves 1.6 way 25 gusts .85"),
            ("grain", "relief fibres 0.35 0.11"),
            ("fine", "from grain\nrelief facets 0.24 0.08"),
        ]);
        let stream = Genome::read(&Library::folder(&d), "stream").unwrap();
        assert_eq!(stream.waves, Some([2., std::f32::consts::FRAC_PI_2, 0.]));
        assert_eq!(stream.flow.depth_m, 0.125);
        assert_eq!(stream.flow.velocity_xz, [-0.3, 0.1]);
        assert_eq!(stream.flow.rain, 12.);
        let pond = Genome::read(&Library::folder(&d), "pond").unwrap();
        assert_eq!((pond.flow.depth_m, pond.flow.velocity_xz, pond.flow.rain), (0., [0., 0.], 0.));
        let detail = Genome::read(&Library::folder(&d), "fine").unwrap().relief.unwrap();
        assert_eq!((detail.profile, detail.mm, detail.slope), (2, 0.24, 0.08));
        for bad in ["waves 2 flow 4", "waves 1 rain -1", "waves 1 depth 0", "waves 1 way NaN",
                    "waves 3 depth inf", "waves 1 typo 3", "relief facets 0 0.5", "relief pits 1 NaN",
                    "relief fibres 1 0.1 2", "from grain\nwaves 1"] {
            fs::write(d.join("bad.gene"), bad).unwrap();
            assert!(Genome::read(&Library::folder(&d), "bad").is_err(), "{bad}");
        }
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn filter_coverage_only_for_plain_cell_ids_read_by_curves() {
        let d = folder(&[("minerals", "gene rock cells 3 2 2.5 number\ngene dark is rock curve .12 .08\ngene pale is rock curve .6 .9\ngene other cells 1 number\ngene worn is other curve .6 .9\ngene dirt fill when other .3 .5")]);
        let g = Genome::read(&Library::folder(&d), "minerals").unwrap();
        fs::remove_dir_all(d).unwrap();
        let pitches: Vec<_> = g.genes.iter().take(5).map(|g| g.row.bed[3]).collect();
        assert_eq!(pitches, [2., 2., 2., 0., 0.]);
    }

    #[test]
    fn shared_displacement_survives_the_last_reader_and_contours_do_not_alias_their_source() {
        let d = folder(&[("ink", "gene flow noise 33\ngene arc bloom 0 0 80 deflect flow 1 -2 3\ngene cut rings 5 deflect flow 0 3 0\ngene ink outline arc .42 1.8 when cut .2 .5\ngene tip is ink height .1")]);
        let g = Genome::read(&Library::folder(&d), "ink").unwrap();
        fs::remove_dir_all(d).unwrap();
        let (flow, arc, cut, ink) = (g.genes[0].row, g.genes[1].row, g.genes[2].row, g.genes[3].row);
        assert_eq!(arc.tend, [flow.slots[0] as f32, 1., -2., 3.]);
        assert_eq!(cut.tend, [flow.slots[0] as f32, 0., 3., 0.]);
        assert_eq!((ink.what[0], ink.slots[2], ink.size[1]), (OUTLINE, arc.slots[0], 1.8));
        assert!(ink.slots[0] >= 0 && ink.slots[0] != ink.slots[2]);
        for bad in ["ink outline grain .4", "ink outline grain .3 0", "ink outline grain .3 -2",
                    "ink noise 3 deflect flow 1 2", "ink is grain deflect flow 1 2 3"] {
            assert!(gene(&bad.split_whitespace().collect::<Vec<_>>()).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_genome_begins_as_another_and_a_dial_turns_a_gene() {
        let d = folder(&[
            ("child", "from parent\nwith dirt 0.5\ngene spots cells 4 dome when big .5 .6   # replaced\n  colour #ff0000 height 2"),
            ("parent", "ground colour #ffffff rough 0.2\ngene big noise 40 curve .4 .6\ngene spots cells 9 height 1"),
            ("dirt", "gene low is height\ngene grey fill when low 0 1 colour #808080"),
        ]);
        let g = Genome::read(&Library::folder(&d), "child big=0.25 dirt=0.5").unwrap();
        let names: Vec<&str> = g.genes.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, ["big", "spots", "dirt.low", "dirt.grey"]);
        assert_eq!((g.genes[0].row.curve[2], g.genes[3].row.curve[2]), (0.25, 0.25));
        assert_eq!((g.genes[1].row.size[0], g.genes[1].row.body[0]), (4., 2.));
        assert_eq!(g.genes[1].row.when[0][0], g.genes[0].row.slots[0] as f32);
        assert_eq!(g.genes[3].row.when[0][0], g.genes[2].row.slots[0] as f32);
        assert_eq!(g.genes[2].row.slots[2], 0);
    }

    #[test]
    fn a_mistake_is_told_with_its_line() {
        let d = folder(&[("bad", "ground rough 0.5\ngene a noise 5\ngene b nose 5"), ("early", "gene a noise 5 when b 0 1\ngene b noise 5")]);
        assert!(Genome::read(&Library::folder(&d), "bad").unwrap_err().contains("bad.gene:3: no process `nose`"));
        assert!(Genome::read(&Library::folder(&d), "early").unwrap_err().contains("reads `b`, which no gene before it makes"));
    }

    #[test]
    fn what_grows_reads_and_is_read_like_any_other() {
        let d = folder(&[("hide", "gene big noise 40\ngene slope noise 9\ngene grain grow 1.2 4 net way 30 loose .2 wider big 2 along slope avoid slope .5 when big .2 .8 curve .1 .6 height -.2\ngene pit is grain colour #000000\ngene gap grow 9 cracks wide .4 near grain\ngene plain grow 3 spots across big")]);
        let g = Genome::read(&Library::folder(&d), "hide grain=0.5").unwrap();
        let slot = |k: usize| g.genes[k].row.slots[0] as f32;
        let (grain, gap, plain) = (&g.genes[2].row, &g.genes[4].row, &g.genes[5].row);
        assert_eq!((grain.what[0], grain.what[1], grain.size[0], grain.size[1], grain.curve[2]), (GROW, 2, 1.2, 4., 0.5));
        assert_eq!((grain.tend, grain.slots[2] as f32, grain.when[0][0]), ([slot(0), 2., slot(1), 0.], slot(1), slot(0)));
        assert_eq!((g.genes[3].row.slots[2] as f32, gap.what[1], gap.b[0], gap.slots[2] as f32), (slot(2), 3, 0.4, slot(2)));
        assert!(grain.bed[2] < 0. && gap.bed[2] > 0. && (plain.tend[2], plain.tend[3]) == (slot(0), 1.));
    }

    #[test]
    fn what_is_drawn_keeps_near_a_signal_or_off_it_too() {
        let d = folder(&[("dirty", "gene grain grow 2 furrows\ngene dirt noise 9 near grain .5 height .1\ngene wear cells 5 dome avoid grain height .1")]);
        let g = Genome::read(&Library::folder(&d), "dirty").unwrap();
        let (grain, dirt, wear) = (&g.genes[0].row, &g.genes[1].row, &g.genes[2].row);
        assert!(grain.slots[0] >= 0 && dirt.slots[2] == grain.slots[0] && wear.slots[2] == grain.slots[0]);
        assert_eq!((dirt.bed[2], wear.bed[2]), (0.15, -0.3));
    }

    /// The second generation asks the same signals again after the first has written, so none of them may lie where the generations add up.
    #[test]
    fn generations_add_up_in_a_place_nobody_else_reads() {
        let d = folder(&[("nested", "gene big noise 40\ngene lie noise 9\ngene grain grow 1.2 4 lines oct 3 gain .6 wider big 2 along lie height -.2\ngene next noise 5\ngene last fill when next 0 1 colour #000000"),
            ("lots", "gene a grow 3 lines oct 2\ngene b fill colour #000000 to #ffffff by a.piece"), ("alone", "gene a grow 3 spots colour #000000 to #ffffff by piece oct 2")]);
        let g = Genome::read(&Library::folder(&d), "nested").unwrap();
        let (grain, next) = (&g.genes[2].row, &g.genes[3].row);
        assert_eq!((grain.size[3], grain.a[0]), (3., 0.6));
        assert!(grain.slots[0] >= 0 && ![grain.tend[0], grain.tend[2]].contains(&(grain.slots[0] as f32)), "{:?} {:?}", grain.slots, grain.tend);
        assert!(next.slots[0] >= 0, "a place nobody reads any more is free again");
        assert!(Genome::read(&Library::folder(&d), "lots").unwrap_err().contains("not one lot of pieces"));
        assert!(Genome::read(&Library::folder(&d), "alone").unwrap_err().contains("not one lot of pieces"));
    }

    #[test]
    fn what_cannot_grow_is_told_with_its_line() {
        let d = folder(&[
            ("shapeless", "ground rough 1\ngene a grow 3 height 1"), ("drawn", "gene a grow 3 net ridge 1"), ("shut", "gene a grow 3 cracks"), ("gaping", "gene a grow 3 lines wide 2"),
            ("lost", "gene a grow 3 lines wider big 2"), ("torn", "gene b noise 4\ngene a grow 3 lines near b avoid b"),
        ]);
        for (name, says) in [
            ("shapeless", "shapeless.gene:2: `grow` needs to know what"), ("drawn", "drawn.gene:1: `grow` draws nothing, so it knows no `ridge`"), ("shut", "shut.gene:1: cracks, and only they"),
            ("gaping", "gaping.gene:1: cracks, and only they"), ("lost", "gene `a` reads `big`, which no gene before it makes"), ("torn", "torn.gene:2: a pattern can keep"),
        ] {
            let e = Genome::read(&Library::folder(&d), name).unwrap_err();
            assert!(e.contains(says), "{e}");
        }
    }

    #[test]
    fn age_comes_after_what_a_thing_is_and_what_it_bears_comes_last() {
        let d = folder(&[
            ("wood", "ground rough .5\nbears moss every 2 size .5 1.5 lean 30 when damp .4 .6\ngene damp noise 40"),
            ("moss", "ground rough 1\nwithout aged"),
            ("aged", "gene low stands height 4 .4\ngene soil is low stain #554433"),
        ]);
        let names = |asked: &str| Genome::read(&Library::folder(&d), asked).unwrap().genes.iter().map(|g| g.name.clone()).collect::<Vec<_>>();
        assert_eq!(names("wood"), ["damp", "aged.low", "aged.soil", "mosss"]);
        assert!(names("moss").is_empty());
        let g = Genome::read(&Library::folder(&d), "wood aged=0.5").unwrap();
        assert_eq!(g.genes[2].row.curve[2], 0.5);
        assert_eq!(g.genes[3].bears, Some(("moss".into(), 4)));
        assert_eq!(g.genes[3].row.when[0][0], g.genes[0].row.slots[0] as f32); // the signal is kept until the last
    }

    #[test]
    fn a_growth_colours_only_where_it_is_and_a_cloud_colours_all() {
        let d = folder(&[("two", "gene start noise 40\ngene crept spread start 9\ngene mat is crept colour #112200 to #447700 by mat\ngene cloud noise 9 stain #ffffff to #888888 by cloud\ngene spot cells 9 dome colour #112200 to #447700 by spot")]);
        let by: Vec<f32> = Genome::read(&Library::folder(&d), "two").unwrap().genes.iter().map(|g| g.row.e[3]).collect();
        assert_eq!(by[2..], [-5., -3., -5.]);
    }

    #[test]
    fn every_genome_in_the_library_reads() {
        let all = Library::built_in();
        assert!(all.names().len() > 40);
        for name in all.names() { Genome::read(&all, &name).unwrap(); }
    }

    #[test]
    fn a_folder_goes_before_the_library_and_a_name_is_no_path() {
        let d = folder(&[("rust", "ground rough .1\nwithout aged")]);
        assert_eq!(Genome::read(&Library::over_built_in(&d), "rust").unwrap().ground.body[1], 0.1);
        assert!(Genome::read(&Library::over_built_in(&d), "copper").is_ok());
        assert!(Genome::read(&Library::folder(&d), "copper").is_err());
        assert!(Library::folder(d.join("sub")).text("../rust").is_none());
        fs::remove_dir_all(d).unwrap();
    }

    /// A flower knows its step, its reach and its petals, and other patterns do not know the word.
    #[test]
    fn a_bloom_is_drawn_with_a_compass() {
        let g = gene(&"f bloom 600 500 200 petals 8 .3 at 10 20 0 over .5 curve .1 .2 colour #ffffff".split(' ').collect::<Vec<_>>()).unwrap();
        assert_eq!((g.row.what[0], &g.row.size[..3], g.row.a[1], g.row.a[2], g.row.c[0]), (14, &[600., 500., 200.][..], 8., 0.3, 0.5));
        assert!(gene(&["f", "noise", "9", "petals", "8"]).is_err());
    }
}
