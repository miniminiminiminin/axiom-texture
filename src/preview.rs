//! A quick look at maps, by the processor alone: the sheet lies under one low lamp and a soft window, as a photographer lays a material down.
//! It is there to choose by. It knows shadows, gloss, metal, varnish and fuzz, but no light inside things: judge those in a renderer.
use crate::maps::{srgb, Layer, Maps};
use rayon::prelude::*;

type V = [f32; 3];
fn add(a: V, b: V) -> V { [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }
fn by(a: V, k: f32) -> V { a.map(|v| v * k) }
fn times(a: V, b: V) -> V { [a[0] * b[0], a[1] * b[1], a[2] * b[2]] }
fn dot(a: V, b: V) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn unit(a: V) -> V { by(a, 1. / dot(a, a).sqrt().max(1e-9)) }
fn mix(a: V, b: V, t: f32) -> V { add(by(a, 1. - t), by(b, t)) }
fn smooth(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0., 1.); t * t * (3. - 2. * t) }

/// What a mirror of that roughness sees in the room: a window high on the left, a paler wall, and a dark floor behind the lens.
fn room(way: V, rough: f32) -> V {
    let soft = 0.10 + 0.9 * rough;
    let window = smooth(soft, -soft, (way[0] + 0.45).abs() - 0.34) * smooth(soft, -soft, (way[1] - 0.42).abs() - 0.30);
    let sky = 0.24 + 0.30 * smooth(-0.8, 0.9, way[1]);
    add(by([1.0, 0.98, 0.94], 2.6 * window / (1. + 1.6 * rough)), by([0.92, 0.97, 1.06], sky))
}

/// A picture of the sheet as wide as `side` pixels, or as wide as its texels if that is less.
pub fn lit(maps: &Maps, side: u32) -> ([u32; 2], Vec<[f32; 3]>) {
    let less = maps.size[0].max(maps.size[1]).div_ceil(side).max(1) as usize;
    let (wide, high) = (maps.size[0] as usize, maps.size[1] as usize);
    let size = [wide / less, high / less];
    let light = unit([-0.62, 0.50, 0.46]);
    let height = maps.layer(Layer::Height);
    let at = |x: i32, y: i32| y.clamp(0, high as i32 - 1) as usize * wide + x.clamp(0, wide as i32 - 1) as usize;
    // How much of the lamp a texel sees over what stands between: a lamp has a width, so its shadows have soft rims.
    let seen = |x: usize, y: usize| -> f32 {
        let (h, flat) = (height[y * wide + x], (light[0] * light[0] + light[1] * light[1]).sqrt());
        let climb = light[2] / flat * maps.texel;
        let (mut over, mut far) = (f32::MIN, 1.5f32);
        for _ in 0..28 {
            let there = height[at((x as f32 + light[0] / flat * far) as i32, (y as f32 - light[1] / flat * far) as i32)];
            over = over.max((there - h - climb * far) / (maps.texel * far));
            far *= 1.17;
        }
        1. - smooth(-0.10, 0.16, over)
    };
    let shade = |x: usize, y: usize| -> V {
        let i = y * wide + x;
        if maps.layer(Layer::Hole)[i] > 0.5 { return [0.012; 3] }
        let n = unit(maps.normal[i]);
        // The lens stands three widths over the middle.
        let p = [(x as f32 / wide as f32 - 0.5), (0.5 - y as f32 / high as f32) * high as f32 / wide as f32, 0.];
        let eye = unit([-p[0], -p[1], 3.]);
        let nv = dot(n, eye).max(0.05);
        let (nl, sun) = (dot(n, light), seen(x, y));
        let h = unit(add(light, eye));
        let gloss = |rough: f32| -> f32 { // GGX, with Hammon's fit for what hides itself
            let a = (rough * rough).max(0.012);
            let d = dot(n, h).max(0.).powi(2) * (a * a - 1.) + 1.;
            let l = nl.max(0.);
            a * a / (std::f32::consts::PI * d * d) * 0.5 / (2. * l * nv * (1. - a) + (l + nv) * a).max(1e-3)
        };
        let back = |f: V, c: f32| f.map(|v| v + (1. - v) * (1. - c).max(0.).powi(5));
        let of = |l: Layer| maps.layer(l)[i].clamp(0., 1.);
        let (rough, metal, coat, coat_rough) = (of(Layer::Roughness), of(Layer::Metal), of(Layer::Coat), of(Layer::CoatRoughness));
        let (colour, open) = (maps.colour(i), maps.open[i]);
        let r = add(by(n, 2. * dot(n, eye)), by(eye, -1.));
        let lamp = 4.6;
        let f = back(mix([0.04; 3], colour, metal), dot(eye, h));
        let wrap = 0.35 * of(Layer::Soft);
        let round = ((nl + wrap) / (1. + wrap)).max(0.) * (sun + (1. - sun) * 0.5 * wrap);
        let mut c = by(times(colour, add(by([1.0, 0.95, 0.88], lamp * round / std::f32::consts::PI), by([0.93, 0.98, 1.08], 0.52 * open * (0.6 + 0.4 * n[1])))), 1. - metal);
        c = add(c, by(f, lamp * nl.max(0.) * sun * gloss(rough)));
        c = add(c, times(back(mix([0.04; 3], colour, metal), nv), by(room(r, rough), (1. - 0.75 * rough * (1. - metal)) * open)));
        c = add(c, by(mix(colour, [1.; 3], 0.4), of(Layer::Fuzz) * 0.5 * (1. - nv.min(1.)).powf(1.5) * open));
        if coat > 0. {
            let k = coat * back([0.04; 3], nv)[0];
            c = add(by(c, 1. - k), by(add(by(room(r, coat_rough), open), [lamp * nl.max(0.) * sun * gloss(coat_rough); 3]), k));
        }
        add(c, by(colour, maps.layer(Layer::Glow)[i]))
    };
    let print = |v: f32| { let v = v * 1.35; srgb(v * (1. + v / 9.) / (1. + v * 0.55)) }; // its lights roll off instead of being cut
    let out = (0..size[0] * size[1]).into_par_iter().map(|k| {
        let (x, y) = (k % size[0] * less, k / size[0] * less);
        let sum = (0..less * less).map(|j| shade(x + j % less, y + j / less)).fold([0.; 3], add);
        by(sum, 1. / (less * less) as f32).map(print)
    }).collect();
    (size.map(|v| v as u32), out)
}
