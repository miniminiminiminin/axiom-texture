//! Grows a sheet on the card: each gene of a genome is one pass of cell.hlsl over all cells at once, and what grows by itself is many small
//! ones of automaton.hlsl on a bed of its own.
use crate::{gene::{Genome, Row, BLUR, GROW, SOW, SPREAD, STANDS}, gpu::{barrier, settle, Gpu}, maps::{Maps, LAYERS}, Result, Sheet};
use std::{cell::Cell, mem::size_of};
use windows::Win32::Graphics::{Direct3D12::*, Dxgi::Common::*};

const SPARE: u32 = 3968; // cell.hlsl's
const ROW: usize = 512;
const STATE: u32 = 36; // numbers a cell keeps
const SMALL: u32 = 9; // copies of one signal
const QUADS: u32 = 4; // of the flat mesh the cells read their places from
const LOAD: u64 = 60_000_000; // cells one job goes over: Windows takes the card back from a job of two seconds, and others may be at work on it

const BORN: usize = 0;
const EXPRESS: usize = 1;
const SHRINK: usize = 2;
const FLOOD: usize = 3;
const RIPEN: usize = 4;
const PLANT: usize = 5;
const TURN: usize = 6;
const DRY: usize = 7;
const NUMBER: usize = 8;
macro_rules! programs {
    ($($n:literal),*) => { [$( include_bytes!(concat!(env!("OUT_DIR"), "/", $n, ".dxil")) ),*] };
}
const PROGRAMS: [&[u8]; 9] = programs!["born", "express", "shrink", "flood", "ripen", "plant", "turn", "dry", "number"];

/// Cells of a bed to a pattern: no more than its maps can show, but never fewer than five; and the fewest that still hold one.
const FINE: [f32; 2] = [5., 8.];
const LEAST: f32 = 4.;
const TELLS: f32 = 3.5; // texels to a pattern, for a further generation to be worth its bed
const CRACKS: u32 = 3;
const FURROWS: u32 = 4;
const GIVES: u32 = 10; // how often a drying sheet gives way to its pull before it is asked again where it tears

/// cell.hlsl's Vertex.
#[repr(C)]
#[derive(Clone, Copy)]
struct Vertex {
    pos: [f32; 3], // metres
    normal: u32,
    uv: [f32; 2],
    along: u32,
    tint: u32,
}

/// The pictures a sheet is grown on, kept for the next one of the same size.
struct Bench {
    size: [u32; 2],
    cells: ID3D12Resource,
    small: ID3D12Resource,
    maps: Vec<ID3D12Resource>,
    _kept: [ID3D12Resource; 2],
}

/// What something grows on by itself: two pictures that take turns, how each cell lies and its rule.
struct Bed {
    like: ([u32; 2], bool, bool), // its size, whether it dries and tears, whether its pieces are told apart
    now: [ID3D12Resource; 2],
    _kept: Vec<ID3D12Resource>,
}

/// A graphics card that grows textures. Making one takes a moment, so keep it for all of them.
pub struct Engine {
    gpu: Gpu,
    pipes: [Option<ID3D12PipelineState>; 9],
    bench: Option<Bench>,
}

impl Engine {
    /// On the fastest card there is.
    pub fn new() -> Result<Engine> {
        Ok(Engine { gpu: Gpu::new()?, pipes: Default::default(), bench: None })
    }
    /// What the card is called.
    pub fn name(&self) -> &str {
        &self.gpu.name
    }

    /// Grow a genome on a flat sheet. What it bears (`bears`) needs a mesh to stand on and is not in the maps; [`Maps::left_out`] names it, and the
    /// patterns that are too fine for the texels.
    pub fn grow(&mut self, genome: &Genome, sheet: &Sheet) -> Result<Maps> {
        let size = sheet.size()?;
        let need: Vec<usize> = [BORN, EXPRESS, RIPEN].into_iter().chain(genome.genes.iter().flat_map(|g| match g.row.what[0] {
            BLUR | STANDS => &[SHRINK][..],
            SPREAD => &[FLOOD],
            GROW => &[PLANT, TURN, DRY, NUMBER],
            _ => &[],
        }).copied()).collect();
        self.ensure(&need)?;
        if self.bench.as_ref().is_none_or(|b| b.size != size) {
            self.bench = None; // the old one first: two of them may not fit
            self.bench = Some(self.gpu.bench(size)?);
        }
        let left_out = match self.run(genome, sheet, size) {
            Ok(told) => told,
            // Nothing of a list that failed halfway may be sent with the next one.
            Err(e) => { self.bench = None; return Err(e) }
        };
        let bench = self.bench.as_ref().unwrap();
        let numbers = |raw: Vec<u8>| raw.chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect::<Vec<f32>>();
        let layers = (0..LAYERS as u32).map(|k| Ok(numbers(self.gpu.read(&bench.cells, k, 4)?))).collect::<Result<Vec<_>>>()?;
        let normal = self.gpu.read(&bench.maps[2], 0, 8)?.chunks_exact(8).map(|t| {
            let [x, y, z] = [0, 2, 4].map(|i| (i16::from_le_bytes([t[i], t[i + 1]]) as f32 / 32767.).max(-1.));
            [x, -z, y] // the sheet lies on the ground and its rows run along z; a picture stands, and its rows run down
        }).collect();
        let open = self.gpu.read(&bench.maps[4], 0, 4)?.chunks_exact(4).map(|t| t[0] as f32 / 255.).collect();
        Ok(Maps { size, texel: sheet.mm[0] / size[0] as f32, layers, normal, open, left_out })
    }

    /// Have these programs ready. The driver takes its time to make one, so several are made at once.
    fn ensure(&mut self, need: &[usize]) -> Result<()> {
        let missing: Vec<usize> = (0..PROGRAMS.len()).filter(|i| need.contains(i) && self.pipes[*i].is_none()).collect();
        let gpu = &self.gpu;
        let made: Vec<_> = std::thread::scope(|s| {
            let begun: Vec<_> = missing.iter().map(|&i| { let gpu = Shared(gpu); s.spawn(move || { let gpu = gpu; gpu.0.pipe(PROGRAMS[i]) }) }).collect();
            begun.into_iter().map(|t| t.join().expect("a driver that does not fall over")).collect()
        });
        for (i, p) in missing.into_iter().zip(made) { self.pipes[i] = Some(p?) }
        Ok(())
    }

    fn run(&self, genome: &Genome, sheet: &Sheet, grid: [u32; 2]) -> Result<Vec<String>> {
        let (gpu, bench) = (&self.gpu, self.bench.as_ref().unwrap());
        let mut left_out = vec![];
        let ready = || unsafe {
            gpu.list.SetDescriptorHeaps(&[Some(gpu.heap.clone())]);
            gpu.list.SetComputeRootSignature(&gpu.root);
        };
        // The sheet lies flat with its middle over the origin of x, as the genomes were written on.
        let [wide, long] = sheet.mm;
        let corners: Vec<Vertex> = (0..=QUADS).flat_map(|i| (0..=QUADS).map(move |j| [i, j].map(|n| n as f32 / QUADS as f32))).map(|[u, v]| Vertex { pos: [(u - 0.5) * wide * 1e-3, 0., v * long * 1e-3], normal: UP, uv: [u, v], along: UP, tint: 0 }).collect();
        let vertices = gpu.upload(&corners)?;
        let view = D3D12_UNORDERED_ACCESS_VIEW_DESC { ViewDimension: D3D12_UAV_DIMENSION_BUFFER, Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 { Buffer: D3D12_BUFFER_UAV { NumElements: corners.len() as u32, StructureByteStride: size_of::<Vertex>() as u32, ..Default::default() } }, ..Default::default() };
        unsafe { gpu.device.CreateUnorderedAccessView(&vertices, None, Some(&view), gpu.handle(SPARE + 4)) };

        let expressed = || genome.genes.iter().filter(|g| g.row.curve[2] != 0.);
        let most = 512 + expressed().map(|g| if g.row.what[0] == GROW { (64 + (GIVES as usize + 3) * g.row.bed[3] as usize) * g.row.size[3] as usize } else { 1 }).sum::<usize>();
        let rows = gpu.buffer((most * ROW) as u64, D3D12_HEAP_TYPE_UPLOAD)?;
        let mut at = std::ptr::null_mut();
        unsafe { rows.Map(0, None, Some(&mut at))? };
        let (used, load) = (Cell::new(0), Cell::new(0u64));
        let run = |which: usize, mut row: Row, level: u32| -> Result<()> { unsafe {
            row.grid = [grid[0], grid[1], 0, sheet.seed];
            row.mesh = [0, QUADS, QUADS, level];
            (row.low, row.high) = ([-wide / 2., 0., 0., 0.], [wide / 2., 0., long, 0.]);
            (row.mm, row.rise) = ([wide, long, 0., 0.], [0., 1., 0., 0.]);
            assert!(used.get() < most, "too many passes for {}", genome.name);
            std::ptr::copy_nonoverlapping(&row as *const Row as *const u8, (at as *mut u8).add(used.get() * ROW), size_of::<Row>());
            gpu.list.SetPipelineState(self.pipes[which].as_ref().unwrap());
            gpu.list.SetComputeRootConstantBufferView(0, rows.GetGPUVirtualAddress() + (used.get() * ROW) as u64);
            let size = match which { PLANT | TURN | DRY | NUMBER => [row.bed[0] as u32, row.bed[1] as u32], SHRINK => grid.map(|v| (v >> level).max(1)), _ => grid };
            gpu.list.Dispatch(size[0].div_ceil(8), size[1].div_ceil(8), 1);
            gpu.list.ResourceBarrier(&[settle()]);
            used.set(used.get() + 1);
            load.set(load.get() + size[0] as u64 * size[1] as u64);
            if load.get() > LOAD {
                gpu.flush()?;
                ready();
                load.set(0);
            }
            Ok(())
        } };
        // One picture is written, or it is looked at.
        let looks = |t: &ID3D12Resource, on: bool| {
            let (a, b) = (D3D12_RESOURCE_STATE_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE);
            unsafe { gpu.list.ResourceBarrier(&[if on { barrier(t, a, b) } else { barrier(t, b, a) }]) }
        };

        ready();
        let fine = (wide / grid[0] as f32).max(long / grid[1] as f32);
        let mut bed: Option<Bed> = None;
        run(BORN, genome.ground, 0)?;
        for gene in expressed() {
            let mut row = gene.row;
            match row.what[0] {
                SOW => left_out.push(format!("`{}`: things that stand on a surface need a mesh, maps have none", gene.name)),
                BLUR | STANDS => {
                    let deep = ((row.size[0] / fine).max(1.).log2() as u32 + 2).min(unsafe { bench.small.GetDesc() }.MipLevels as u32);
                    (0..deep).try_for_each(|m| run(SHRINK, row, m))?;
                    looks(&bench.small, true);
                    run(EXPRESS, row, 0)?;
                    looks(&bench.small, false);
                }
                SPREAD => {
                    run(FLOOD, row, 0)?;
                    let far = ((row.size[0] / fine) as u32).clamp(4, grid[0].max(grid[1])).next_power_of_two() / 2;
                    let mut steps: Vec<u32> = std::iter::successors(Some(far), |s| (*s > 1).then_some(s / 2)).chain([5, 3, 2, 1, 1]).collect();
                    steps.extend(std::iter::repeat_n(1, steps.len() % 2)); // an even number, so that the last word stands in the first picture
                    for (k, step) in steps.into_iter().enumerate() {
                        row.what[1] = k as u32;
                        run(FLOOD, row, step)?;
                    }
                    run(EXPRESS, row, 0)?;
                }
                GROW => {
                    let cracks = row.what[1] == CRACKS;
                    // A bed for a generation: the smallest there will be says how fine it is. None if the texels cannot hold that.
                    let bedded = |row: &Row| {
                        let small = row.size[0].min(row.size[1]) * row.tend[1].min(1.);
                        let size = [wide, long].map(|mm| ((mm / small * if cracks { 2. * FINE[1] } else { (small / fine).clamp(FINE[0], FINE[1]) }).ceil() as u32).clamp(32, 4096));
                        let holds = small * (size[0] as f32 / wide).min(size[1] as f32 / long);
                        if holds < LEAST || small / fine < if row.c[0] > 0. { TELLS } else { 2.5 } { Err(small) } else { Ok(size) }
                    };
                    // Each generation is half as wide as the one before and has `gain` of its strength; one finer than the texels is not there.
                    let mut born = vec![];
                    for k in 0..row.size[3] as i32 {
                        let (half, share) = (0.5f32.powi(k), row.a[0].powi(k));
                        let young = Row { size: [row.size[0] * half, row.size[1] * half, row.size[2] * half, row.size[3]], b: [row.b[0] * half, row.b[1], row.b[2], row.b[3]], c: [k as f32, share, 1., 0.], ..row };
                        match bedded(&young) {
                            Ok(size) => born.push((young, size)),
                            Err(small) => {
                                if k == 0 { left_out.push(format!("`{}`: a pattern of {small} mm is too fine for texels of {fine:.3} mm", gene.name)) }
                                break;
                            }
                        }
                    }
                    if born.is_empty() {
                        row.what[0] = 0; // what comes after may still ask for it
                        row.curve = [2., 3., 1., 1.];
                        run(EXPRESS, row, 0)?;
                        continue;
                    }
                    let (many, all) = (born.len(), 1. / born.iter().map(|b| b.0.c[1] * b.0.c[1]).sum::<f32>().sqrt());
                    for (k, (mut row, size)) in born.into_iter().enumerate() {
                        (row.c[2], row.c[3]) = (all, (k + 1 < many) as u32 as f32);
                        let pieces = row.slots[1] >= 0 || row.e[3] == -2. || row.what[1] == FURROWS;
                        let like = (size, cracks, pieces);
                        if bed.as_ref().is_none_or(|b| b.like != like) {
                            gpu.flush()?; // the card may still be at work on the last one
                            load.set(0);
                            drop(bed.take());
                            bed = Some(gpu.bed(like)?);
                            ready();
                        }
                        let now = &bed.as_ref().unwrap().now;
                        let (turns, bent) = (row.bed[3] as u32, row.from[3]);
                        (row.bed[0], row.bed[1]) = (size[0] as f32, size[1] as f32);
                        run(PLANT, row, 0)?;
                        let mut side = 0;
                        if cracks {
                            // It shrinks slowly: first a few long cracks, then what is left between them parts again and again.
                            for t in 0..turns {
                                let gone = t as f32 / turns as f32;
                                let mut dried = Row { bed: [row.bed[0], row.bed[1], 0.55 + 0.95 * gone, 0.], ..row };
                                for _ in 0..GIVES { run(DRY, dried, 2 + side)?; side ^= 1 }
                                run(DRY, dried, 4 + side)?;
                                dried.from[3] = 1. - 0.9 * gone;
                                run(DRY, dried, 6 + side)?;
                            }
                            // What is read afterwards lies in the first picture.
                            if side == 1 { run(DRY, Row { bed: [row.bed[0], row.bed[1], 0., 0.], ..row }, 3)? }
                        } else {
                            // Every other turn it calms, which leaves it in the other picture; so often that it ends in the first.
                            for t in 0..turns {
                                row.from[3] = t as f32 / turns as f32;
                                let calms = t & 1 == 1 && t / 2 < (turns / 2) & !1;
                                for does in [0, 1, 4 | ((t / 2) << 3)].into_iter().take(2 + calms as usize) {
                                    let k = ((does & 1) ^ side) as usize;
                                    looks(&now[k], true);
                                    run(TURN, row, does | side << 1)?;
                                    looks(&now[k], false);
                                }
                                side ^= calms as u32;
                            }
                        }
                        row.from[3] = bent; // how old it is has been told there; from here on it says whether its curve is a `ramp`
                        looks(&now[0], true);
                        // Between cracks as many turns as a piece is wide.
                        if pieces { for t in 0..if cracks { 60 } else { 13 } { run(NUMBER, row, t)? } }
                        run(EXPRESS, row, 0)?;
                        looks(&now[0], false);
                    }
                }
                _ => run(EXPRESS, row, 0)?,
            }
        }
        run(RIPEN, genome.ground, 0)?;
        gpu.flush()?;
        Ok(left_out)
    }
}

/// (0, 1, 0) as cell.hlsl's `oct` packs it.
const UP: u32 = 32768 | 65535 << 16;

/// A device may make programs on many threads at once; only the list may not be shared, and `pipe` leaves that alone.
struct Shared<'a>(&'a Gpu);
unsafe impl Send for Shared<'_> {}

impl Gpu {
    fn texture(&self, size: [u32; 2], layers: u32, mips: u32, format: DXGI_FORMAT) -> windows::core::Result<ID3D12Resource> {
        let desc = D3D12_RESOURCE_DESC { Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D, Width: size[0] as u64, Height: size[1], DepthOrArraySize: layers as u16, MipLevels: mips as u16, Format: format, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS, ..Default::default() };
        let mut made: Option<ID3D12Resource> = None;
        unsafe { self.device.CreateCommittedResource(&D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() }, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, None, &mut made)? };
        Ok(made.unwrap())
    }
    /// Let the programs write one level of a picture under `slot`.
    fn written(&self, t: &ID3D12Resource, level: u32, slot: u32) {
        let view = D3D12_UNORDERED_ACCESS_VIEW_DESC { Format: unsafe { t.GetDesc() }.Format, ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D, Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_UAV { MipSlice: level, PlaneSlice: 0 } } };
        unsafe { self.device.CreateUnorderedAccessView(t, None, Some(&view), self.handle(slot)) };
    }
    /// Let them sample it.
    fn sampled(&self, t: &ID3D12Resource, slot: u32) {
        let desc = unsafe { t.GetDesc() };
        let view = D3D12_SHADER_RESOURCE_VIEW_DESC { Format: desc.Format, ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D, Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING, Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_SRV { MipLevels: desc.MipLevels as u32, ..Default::default() } } };
        unsafe { self.device.CreateShaderResourceView(t, Some(&view), self.handle(slot)) };
    }
    fn bench(&self, size: [u32; 2]) -> Result<Bench> {
        let cells = self.texture(size, STATE, 1, DXGI_FORMAT_R32_FLOAT)?;
        let view = D3D12_UNORDERED_ACCESS_VIEW_DESC { Format: DXGI_FORMAT_R32_FLOAT, ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2DARRAY, Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 { Texture2DArray: D3D12_TEX2D_ARRAY_UAV { ArraySize: STATE, ..Default::default() } } };
        unsafe { self.device.CreateUnorderedAccessView(&cells, None, Some(&view), self.handle(SPARE)) };
        let four = DXGI_FORMAT_R32G32B32A32_FLOAT;
        let kept = [self.texture(size, 1, 1, four)?, self.texture(size, 1, 1, four)?]; // where every cell lies, and which way it faces
        (0..2).for_each(|k| self.written(&kept[k], 0, SPARE + 1 + k as u32));
        let mips = SMALL.min(size[0].min(size[1]).ilog2());
        let small = self.texture(size, 1, mips, DXGI_FORMAT_R32_FLOAT)?;
        (0..mips).for_each(|m| self.written(&small, m, SPARE + 8 + m));
        self.sampled(&small, SPARE + 3);
        let eight = DXGI_FORMAT_R8G8B8A8_UNORM;
        let maps = [eight, eight, DXGI_FORMAT_R16G16B16A16_SNORM, eight, eight].into_iter().map(|f| self.texture(size, 1, 1, f)).collect::<windows::core::Result<Vec<_>>>()?;
        maps.iter().enumerate().for_each(|(k, t)| self.written(t, 0, SPARE + 24 + k as u32));
        Ok(Bench { size, cells, small, maps, _kept: kept })
    }
    fn bed(&self, like: ([u32; 2], bool, bool)) -> Result<Bed> {
        let (size, cracks, pieces) = like;
        // Half numbers do for a pattern, and are read in half the time. Not for what a crack is torn by.
        let (one, four) = if cracks { (DXGI_FORMAT_R32_FLOAT, DXGI_FORMAT_R32G32B32A32_FLOAT) } else { (DXGI_FORMAT_R16_FLOAT, DXGI_FORMAT_R16G16B16A16_FLOAT) };
        let now = [self.texture(size, 1, 1, one)?, self.texture(size, 1, 1, one)?];
        for (k, t) in now.iter().enumerate() {
            self.written(t, 0, SPARE + 76 + k as u32);
            self.sampled(t, SPARE + 78 + k as u32);
        }
        let mut kept = vec![(four, 80), (four, 81)];
        if pieces { kept.extend([(DXGI_FORMAT_R32_FLOAT, 83), (DXGI_FORMAT_R32_FLOAT, 84)]) }
        let kept = kept.into_iter().map(|(format, slot)| { let t = self.texture(size, 1, 1, format)?; self.written(&t, 0, SPARE + slot); Ok(t) }).collect::<Result<Vec<_>>>()?;
        Ok(Bed { like, now, _kept: kept })
    }
}
const _: () = assert!(size_of::<Row>() <= ROW);
