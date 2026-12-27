# axiom-texture

[![ci](https://github.com/miniminiminiminin/axiom-texture/actions/workflows/ci.yml/badge.svg)](https://github.com/miniminiminiminin/axiom-texture/actions/workflows/ci.yml)

**Grow physically based textures from a few lines of text.** No scans, no pictures, no trained model: every texel is computed on the graphics card by *genes*,
lines of a small language that are expressed one after another in every cell of a surface, and by cellular automata that settle grain, pores, furrows and cracks
among themselves. Colour, height, normal, roughness and metal come out of one history, so dirt lies where the surface is low and wear where it is high.

![Sixteen materials: leather, mud, rust, copper, terrazzo, bark, flaking paint, limewash, tweed, galvanised steel, granite, moss, burlap, a worktop, river stones, cork](docs/materials.jpg)

[한국어](README.ko.md) · [The gene language](docs/language.md)

## Use it

Needs Windows 10 or 11, a Direct3D 12 card whose driver knows shader model 6.6, [Rust](https://rustup.rs) 1.87 or newer, and the Windows SDK 10.0.22621 or newer (for `dxc.exe`; or set `DXC` to
[one of your own](https://github.com/microsoft/DirectXShaderCompiler/releases)).

```
cargo run --release -- leather "rust dust=0.4" --out out
cargo run --release -- mud --size 300 --texel 0.15 --seed 7
cargo run --release -- --list
```

Each genome becomes a lit preview, `leather.png`, and its maps:

![The colour, height, normal and roughness maps of the leather](docs/maps.jpg)

| File | |
|---|---|
| `-colour` | base colour, sRGB, 8 bit |
| `-normal` | OpenGL style (green up), 16 bit |
| `-height` | 16 bit; the `.json` beside it says how many mm black and white are |
| `-roughness` `-metal` `-open` | 8 bit; `open` is how much of the sky a texel sees (ambient occlusion) |
| `-coat` `-coat_roughness` `-fuzz` `-soft` `-hole` `-glow` `-film` `-deep` `-through` | only where the material has some |

A 1000 x 1000 sheet takes about 0.2 s on an RTX 5060 Ti, with reading it back; the first one of a run about 2 s more, while the driver makes the programs.

## Write a material

```
# Iron that is going: save it as mine/plate.gene
ground colour #6f7275 rough .35 metal 1
gene lie noise 60 oct 5 curve .46 .60
gene rust_ is lie colour #5f3420 to #8a4f2c by lie rough .9 metal 0 height .1
gene bite grow 2.4 spots vary 1 jitter 2 near lie .3 when rust_ .3 .9 curve .5 .95 height -.25 stain #6b4a3a
gene powder noise 3 oct 6 gain .7 curve .5 .8 when rust_ .3 .9 colour #b07a4c much .5
with scratched
```
```
cargo run --release -- plate --genes mine
```

[docs/language.md](docs/language.md) is the whole language. The files in [genes](genes) are the best examples; a mistake is told with its line.

## From Rust

```rust
use axiom_texture::{maps::Layer, Engine, Genome, Library, Sheet};

let genome = Genome::read(&Library::over_built_in("mine"), "plate scratched=0.5")?;
let maps = Engine::new()?.grow(&genome, &Sheet { mm: [120., 120.], texel: 0.1, seed: 1 })?;
let rough: &[f32] = maps.layer(Layer::Roughness);
maps.save("out".as_ref(), "plate")?;
```

`cargo test` checks the language; `cargo test -- --ignored` also what the card grows.

## What it does not do

- **Sheets do not tile.** The edges of a sheet do not meet. Grow a piece as large as you need, up to 4096 x 4096 texels, or another `seed`.
- **Flat sheets only.** Genomes may ask for things that stand on the surface (`bears`) or for a body of their own (`form`); those are read and left alone. What is left out is told.
- **Windows only.** The language reads anywhere, the shaders are HLSL for Direct3D 12. A 4096 x 4096 sheet takes about 3.5 GB of the card's memory.
- **The preview is for choosing.** It knows gloss, shadow, varnish and metal, but no light inside things: judge marble and wax in a renderer.

## How it works

[`gene.rs`](src/gene.rs) reads a genome into rows and gives every signal a place on the card. [`grower.rs`](src/grower.rs) hands them over one by one.
[`cell.hlsl`](src/shaders/cell.hlsl) runs a row in all cells at once: a pattern, a curve, a switch, a product. [`automaton.hlsl`](src/shaders/automaton.hlsl) is the process nobody draws.

It stands on published work: patterns that settle by Swift and Hohenberg's equation (1977), random numbers by Jarzynski and Olano's PCG3D (*Hash Functions for GPU
Rendering*, JCGT 2020), Perlin's gradient noise and Worley's cells, and GGX with Hammon's approximation in the preview.

## Licence

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), as you like, for the code and the genomes. What you grow with it is yours. Unless you say otherwise, a contribution you hand in is licensed the same way.
