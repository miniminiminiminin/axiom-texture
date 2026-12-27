//! What a card grows. These need one that knows shader model 6.6: `cargo test --release -- --ignored`.
#![cfg(windows)]
use axiom_texture::{maps::Layer, Engine, Genome, Library, Maps, Sheet};
use std::{fs, path::PathBuf, sync::{Mutex, MutexGuard}};

/// One test at a time has the card.
fn card() -> (Engine, MutexGuard<'static, ()>) {
    static TURN: Mutex<()> = Mutex::new(());
    let turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    (Engine::new().unwrap(), turn)
}
fn genome(name: &str, text: &str) -> Genome {
    let d: PathBuf = std::env::temp_dir().join(format!("axiom-texture-grow-{}-{name}", std::process::id()));
    fs::create_dir_all(&d).unwrap();
    fs::write(d.join(format!("{name}.gene")), text).unwrap();
    let g = Genome::read(&Library::folder(&d), name).unwrap();
    fs::remove_dir_all(d).unwrap();
    g
}
const SMALL: Sheet = Sheet { mm: [60., 40.], texel: 0.125, seed: 1 };

#[test]
#[ignore = "needs a graphics card"]
fn the_same_seed_grows_the_same_and_another_does_not() {
    let (mut engine, _turn) = card();
    let g = Genome::read(&Library::built_in(), "leather").unwrap();
    let first = engine.grow(&g, &SMALL).unwrap();
    // Something else between them, on a sheet of another size: nothing of it may stay behind.
    engine.grow(&Genome::read(&Library::built_in(), "mud").unwrap(), &Sheet { mm: [40., 40.], ..SMALL }).unwrap();
    let again = engine.grow(&g, &SMALL).unwrap();
    let other = engine.grow(&g, &Sheet { seed: 2, ..SMALL }).unwrap();
    assert_eq!(first.size, [480, 320]);
    assert!(first.layer(Layer::Height) == again.layer(Layer::Height) && first.normal == again.normal);
    assert!((0..first.open.len()).all(|i| first.colour(i) == again.colour(i)));
    assert!(first.layer(Layer::Height) != other.layer(Layer::Height));
}

/// Height rises to the right and down the picture: the surface leans to the left and up it. (cell.hlsl `leaning` keeps two hundredths of the bare
/// sheet's own normal, so a slope of 1 in 6 reads -0.1612 and not -0.1644.)
#[test]
#[ignore = "needs a graphics card"]
fn normals_point_as_a_picture_stands() {
    let (mut engine, _turn) = card();
    for (signal, want) in [("across", [-0.1612, 0.]), ("along", [0., 0.2379])] {
        let maps = engine.grow(&genome("ramp", &format!("ground rough .5\nwithout aged\ngene slope is {signal} ramp 0 1 ragged 0 height 10")), &SMALL).unwrap();
        let mid = maps.normal[(maps.size[1] / 2 * maps.size[0] + maps.size[0] / 2) as usize];
        assert!((mid[0] - want[0]).abs() < 2e-3 && (mid[1] - want[1]).abs() < 2e-3, "{signal}: {mid:?}");
        let [low, high] = maps.heights();
        assert!(low < 0.05 && high > 9.95, "{low} {high}");
    }
}

/// One pattern width is a drawing; what is real has something to tell at every width. Generations fill the widths below the first, lie as it
/// does, and leave how much of the pattern there is on the whole as it was.
#[test]
#[ignore = "needs a graphics card"]
fn generations_tell_something_at_every_width() {
    let (mut engine, _turn) = card();
    // How much neighbours a quarter of a mm apart differ along the lines and across them, and how much there is of it.
    let mut told = |more: &str| {
        let maps = engine.grow(&genome("lines", &format!("ground colour #808080 rough 0\nwithout aged\ngene a grow 4 16 lines way 90 loose 0 vary 0 {more} rough 1")), &Sheet { mm: [60.; 2], texel: 0.08, seed: 1 }).unwrap();
        let (rough, wide) = (maps.layer(Layer::Roughness), maps.size[0] as usize);
        let by = (0.25 / maps.texel).round() as usize;
        let differ = |step: usize| (rough.windows(step + 1).step_by(7).map(|w| (w[step] - w[0]).powi(2)).sum::<f32>() / (rough.len() / 7) as f32).sqrt();
        let (a, b) = (differ(by), differ(by * wide));
        (a.min(b), a.max(b), rough.iter().sum::<f32>() / rough.len() as f32)
    };
    let (one, four, many) = (told(""), told("oct 4 gain .5"), told("oct 8 gain .5"));
    assert!(four.1 > 1.25 * one.1, "nothing finer grew: {one:?} {four:?}");
    assert!(four.0 < 0.6 * four.1, "the finer ones do not lie as the first does: {four:?}");
    assert!((four.2 - one.2).abs() < 0.04, "there is more or less of it than before: {one:?} {four:?}");
    assert!((many.2 - four.2).abs() < 0.04, "generations finer than the texels must be left out: {four:?} {many:?}");
}

#[test]
#[ignore = "needs a graphics card"]
fn what_the_maps_cannot_show_is_told() {
    let (mut engine, _turn) = card();
    let maps = engine.grow(&genome("fine", "ground rough .5\nbears moss every 2 size 1 2\ngene grain grow .2 spots height .1"), &SMALL).unwrap();
    assert_eq!(maps.left_out.len(), 2, "{:?}", maps.left_out);
    assert_eq!(maps.heights(), [0., 0.]);
}

#[test]
#[ignore = "needs a graphics card"]
fn every_genome_grows_sound_numbers() {
    let (mut engine, _turn) = card();
    let all = Library::built_in();
    for name in all.names() {
        let maps = engine.grow(&Genome::read(&all, &name).unwrap(), &Sheet { mm: [48.; 2], texel: 0.1875, seed: 3 }).unwrap();
        let sound = |l: Layer| maps.layer(l).iter().all(|v| v.is_finite());
        assert!([Layer::Height, Layer::Red, Layer::Roughness, Layer::Metal, Layer::Coat].into_iter().all(sound), "{name}");
        assert!(maps.normal.iter().all(|n| n[2] > 0. && (n.iter().map(|v| v * v).sum::<f32>() - 1.).abs() < 0.01), "{name}");
        // A name in the library that comes out as one flat grey would be of no use to anybody.
        assert!(spread(&maps) > 1e-4, "{name} is blank");
    }
}
fn spread(maps: &Maps) -> f32 {
    let of = |v: &dyn Fn(usize) -> f32| { let n = maps.open.len(); let mean = (0..n).map(v).sum::<f32>() / n as f32; (0..n).map(|i| (v(i) - mean).powi(2)).sum::<f32>() / n as f32 };
    of(&|i| maps.colour(i)[1]).sqrt() + of(&|i| maps.layer(Layer::Height)[i]).sqrt()
}

#[test]
#[ignore = "needs a graphics card"]
fn maps_become_files() {
    let (mut engine, _turn) = card();
    let d = std::env::temp_dir().join(format!("axiom-texture-files-{}", std::process::id()));
    let maps = engine.grow(&Genome::read(&Library::built_in(), "ember").unwrap(), &SMALL).unwrap();
    let files = maps.save(&d, "ember").unwrap();
    for must in ["colour", "normal", "height", "roughness", "metal", "open", "glow"] {
        assert!(files.contains(&format!("ember-{must}.png")), "{files:?}");
        assert!(d.join(format!("ember-{must}.png")).is_file());
    }
    assert!(fs::read_to_string(d.join("ember.json")).unwrap().contains("\"glow_white\""));
    fs::remove_dir_all(d).unwrap();
}
