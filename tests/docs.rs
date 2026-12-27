//! What the documents show is what the program reads.
use axiom_texture::{Genome, Library};

fn read(name: &str, shown: &str) -> Genome {
    let d = std::env::temp_dir().join(format!("axiom-texture-docs-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join(format!("{name}.gene")), shown).unwrap();
    let g = Genome::read(&Library::over_built_in(&d), name).unwrap();
    std::fs::remove_dir_all(d).unwrap();
    g
}

#[test]
fn the_genome_of_the_readme_reads() {
    let text = include_str!("../README.md").replace('\r', "");
    let g = read("plate", text.split("```\n").find(|t| t.starts_with("# Iron that is going")).unwrap());
    assert!(g.genes.iter().any(|g| g.name == "bite") && g.genes.iter().any(|g| g.name.starts_with("scratched.")));
}

#[test]
fn the_first_genome_of_the_language_reference_reads() {
    let text = include_str!("../docs/language.md").replace('\r', "");
    let g = read("shown", text.split("```\n").nth(1).unwrap());
    let names: Vec<&str> = g.genes.iter().map(|g| g.name.as_str()).take(3).collect();
    assert_eq!(names, ["damp", "dark", "sand"]);
    assert_eq!(g.genes[2].row.body[0], 0.3);
}
