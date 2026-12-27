//! Four pieces of one material, and the lowest and highest place of each: `cargo run --release --example seeds -- leather`.
#[cfg(windows)]
fn main() -> axiom_texture::Result<()> {
    use axiom_texture::{Engine, Genome, Library, Sheet};
    let name = std::env::args().nth(1).unwrap_or("leather".into());
    let genome = Genome::read(&Library::built_in(), &name)?;
    let mut engine = Engine::new()?;
    for seed in 1..=4 {
        let maps = engine.grow(&genome, &Sheet { seed, ..Default::default() })?;
        let [low, high] = maps.heights();
        maps.save("out".as_ref(), &format!("{}-{seed}", genome.name))?;
        println!("seed {seed}: {low:.2} to {high:.2} mm");
    }
    Ok(())
}
#[cfg(not(windows))]
fn main() {}
