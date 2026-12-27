//! axiom-texture: grow genomes into maps from the command line.
use axiom_texture::{Library, Result, Sheet};

const HELP: &str = "axiom-texture GENOME... [options]      grow each genome into texture maps
axiom-texture --list                   the names of all genomes

A GENOME is a name and any dials: rust   \"rust dust=0.4\"   \"copper aged=0\"

  --out DIR        where the pictures go                     (out)
  --size MM[xMM]   how large a piece is grown                (100)
  --texel MM       how wide a texel is                       (0.1)
  --seed N         another piece of the same material        (1)
  --genes DIR      a folder of your own .gene files, before the built-in ones
  --preview        only a lit picture of each, no maps";

struct Asked {
    genomes: Vec<String>,
    sheet: Sheet,
    out: String,
    library: Library,
    preview: bool,
}

fn asked(args: &[String]) -> Result<Asked> {
    let mut a = Asked { genomes: vec![], sheet: Sheet::default(), out: "out".into(), library: Library::built_in(), preview: false };
    let mut rest = args.iter();
    while let Some(w) = rest.next() {
        let mut value = || rest.next().ok_or(format!("{w} needs something after it"));
        let number = |v: &str| v.parse::<f32>().map_err(|_| format!("`{v}` is not a number"));
        match w.as_str() {
            "--out" => a.out = value()?.clone(),
            "--size" => { let v = value()?; a.sheet.mm = match v.split_once('x') { Some((x, y)) => [number(x)?, number(y)?], None => [number(v)?; 2] } }
            "--texel" => a.sheet.texel = number(value()?)?,
            "--seed" => { let v = value()?; a.sheet.seed = v.parse().map_err(|_| format!("`{v}` is not a whole number"))? }
            "--genes" => {
                let folder = value()?;
                if !std::path::Path::new(folder).is_dir() { return Err(format!("there is no folder {folder}").into()) }
                a.library = Library::over_built_in(folder);
            }
            "--preview" => a.preview = true,
            _ if w.starts_with('-') => return Err(format!("no option `{w}`; --help lists them").into()),
            _ => a.genomes.push(w.clone()),
        }
    }
    a.sheet.size()?;
    Ok(a)
}

#[cfg(windows)]
fn grow(a: &Asked) -> Result<()> {
    use axiom_texture::{maps::save_picture, preview, Engine, Genome};
    use std::{path::Path, time::Instant};
    // All of them are read before any is grown: a slip in the last one is told at once.
    let all = a.genomes.iter().map(|g| Genome::read(&a.library, g)).collect::<std::result::Result<Vec<_>, _>>()?;
    let mut engine = Engine::new()?;
    println!("{}", engine.name());
    let out = Path::new(&a.out);
    std::fs::create_dir_all(out)?;
    let mut done: Vec<String> = vec![];
    for g in &all {
        let begun = Instant::now();
        let maps = engine.grow(g, &a.sheet)?;
        let took = begun.elapsed();
        // The same genome with other dials is another picture.
        let mut name = g.name.clone();
        for n in 2.. { if !done.contains(&name) { break } name = format!("{}-{n}", g.name) }
        if !a.preview { maps.save(out, &name)?; }
        let (size, picture) = preview::lit(&maps, 1024);
        save_picture(&out.join(format!("{name}.png")), size, &picture)?;
        println!("{name}: {} x {} texels of {:.3} mm in {:.0} ms", maps.size[0], maps.size[1], maps.texel, took.as_secs_f32() * 1e3);
        maps.left_out.iter().for_each(|l| println!("  left out {l}"));
        done.push(name);
    }
    println!("{}", out.display());
    Ok(())
}
#[cfg(not(windows))]
fn grow(_: &Asked) -> Result<()> {
    Err("growing needs Windows and Direct3D 12; elsewhere this crate only reads genomes".into())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        println!("{HELP}");
        return;
    }
    let done = asked(&args.iter().filter(|a| *a != "--list").cloned().collect::<Vec<_>>()).and_then(|a| {
        if args.iter().any(|a| a == "--list") {
            println!("{}", a.library.names().join("\n"));
            return Ok(());
        }
        if a.genomes.is_empty() { return Err("which genome? --list names them".into()) }
        grow(&a)
    });
    if let Err(e) = done { eprintln!("{e}"); std::process::exit(1) }
}
