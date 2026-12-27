//! Textures grown from genes. A material is a text file, one gene a line; the graphics card expresses the lines one after another in every
//! cell of a sheet, so that colour, height, roughness, metal and the rest come out of the same history and agree with each other.
//!
//! ```no_run
//! # #[cfg(not(windows))]
//! # fn main() {}
//! # #[cfg(windows)]
//! # fn main() -> axiom_texture::Result<()> {
//! use axiom_texture::{Engine, Genome, Library, Sheet};
//!
//! let genome = Genome::read(&Library::built_in(), "rust dust=0.4")?;
//! let maps = Engine::new()?.grow(&genome, &Sheet { mm: [120., 120.], texel: 0.1, seed: 1 })?;
//! maps.save("out".as_ref(), "rust")?;
//! # Ok(())
//! # }
//! ```
//!
//! Reading genomes ([`gene`]) works everywhere; growing them ([`Engine`]) needs Windows and a Direct3D 12 card with shader model 6.6.
pub mod gene;
#[cfg(windows)]
mod gpu;
#[cfg(windows)]
mod grower;
pub mod maps;
pub mod preview;

pub use gene::{Genome, Library};
#[cfg(windows)]
pub use grower::Engine;
pub use maps::Maps;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

/// A flat piece of a surface to be grown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sheet {
    /// How large it is, mm.
    pub mm: [f32; 2],
    /// How wide one texel is, mm.
    pub texel: f32,
    /// Another number cuts another piece of the same material.
    pub seed: u32,
}
impl Default for Sheet {
    fn default() -> Sheet {
        Sheet { mm: [100.; 2], texel: 0.1, seed: 1 }
    }
}
/// Texels to a side, at least and at most.
pub const SIDES: [u32; 2] = [32, 4096];

impl Sheet {
    /// How many texels it has, a multiple of eight each way.
    pub fn size(&self) -> Result<[u32; 2]> {
        let sound = |v: f32| v.is_finite() && v > 0.;
        if !(self.mm.iter().all(|v| sound(*v)) && sound(self.texel)) { return Err("a sheet and its texels need a size above 0 mm".into()) }
        let size = self.mm.map(|l| ((l / self.texel) as u32).next_multiple_of(8));
        if size.iter().any(|n| !(SIDES[0]..=SIDES[1]).contains(n)) {
            return Err(format!("{} x {} mm at {} mm a texel is {} x {} texels; a side has {} to {}", self.mm[0], self.mm[1], self.texel, size[0], size[1], SIDES[0], SIDES[1]).into());
        }
        Ok(size)
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn a_sheet_that_cannot_be_grown_is_told() {
        assert_eq!(Sheet::default().size().unwrap(), [1000, 1000]);
        assert_eq!(Sheet { mm: [100., 51.], ..Default::default() }.size().unwrap(), [1000, 512]);
        for bad in [Sheet { texel: 0., ..Default::default() }, Sheet { texel: f32::NAN, ..Default::default() }, Sheet { mm: [-1., 9.], ..Default::default() }, Sheet { texel: 0.001, ..Default::default() }, Sheet { mm: [1.; 2], ..Default::default() }] {
            assert!(bad.size().is_err(), "{bad:?}");
        }
    }
}
