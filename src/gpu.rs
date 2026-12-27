//! The little of Direct3D 12 the grower needs: a card, one list of work, one heap of descriptors, programs, buffers, and numbers read back.
use std::{ffi::c_void, mem::{size_of_val, transmute_copy, ManuallyDrop}, slice::from_raw_parts};
use windows::{
    core::{Interface, Result, PCWSTR},
    Win32::{
        Foundation::{CloseHandle, HANDLE},
        Graphics::{Direct3D::D3D_FEATURE_LEVEL_12_0, Direct3D12::*, Dxgi::{Common::*, *}},
        System::Threading::{CreateEventW, WaitForSingleObject, INFINITE},
    },
};

pub struct Gpu {
    pub name: String,
    pub device: ID3D12Device,
    pub list: ID3D12GraphicsCommandList,
    pub heap: ID3D12DescriptorHeap,
    pub root: ID3D12RootSignature,
    queue: ID3D12CommandQueue,
    pool: ID3D12CommandAllocator,
    fence: ID3D12Fence,
    wait: HANDLE,
    ticket: std::cell::Cell<u64>,
}

impl Gpu {
    /// The fastest card there is.
    pub fn new() -> crate::Result<Gpu> {
        unsafe {
            let factory: IDXGIFactory6 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0))?;
            let adapter: IDXGIAdapter1 = factory.EnumAdapterByGpuPreference(0, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE)?;
            let told = adapter.GetDesc1()?.Description;
            let name = String::from_utf16_lossy(&told[..told.iter().position(|c| *c == 0).unwrap_or(told.len())]);
            let mut device: Option<ID3D12Device> = None;
            D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_12_0, &mut device)?;
            let device = device.ok_or("no Direct3D 12 device")?;
            // Every table is found by its number in the heap, which came with 6.6; and the maps are written and read in formats of several numbers.
            let mut model = D3D12_FEATURE_DATA_SHADER_MODEL { HighestShaderModel: D3D_SHADER_MODEL_6_6 };
            let mut can = D3D12_FEATURE_DATA_D3D12_OPTIONS::default();
            let knows = device.CheckFeatureSupport(D3D12_FEATURE_SHADER_MODEL, &mut model as *mut _ as *mut c_void, size_of_val(&model) as u32).is_ok() && model.HighestShaderModel.0 >= D3D_SHADER_MODEL_6_6.0;
            device.CheckFeatureSupport(D3D12_FEATURE_D3D12_OPTIONS, &mut can as *mut _ as *mut c_void, size_of_val(&can) as u32)?;
            if !knows || can.ResourceBindingTier.0 < D3D12_RESOURCE_BINDING_TIER_3.0 || !can.TypedUAVLoadAdditionalFormats.as_bool() {
                return Err(format!("{name} does not know shader model 6.6 with a heap that is indexed directly; a newer driver may").into());
            }
            let queue: ID3D12CommandQueue = device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_DIRECT, ..Default::default() })?;
            let pool: ID3D12CommandAllocator = device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)?;
            let list: ID3D12GraphicsCommandList = device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &pool, None)?;
            let heap: ID3D12DescriptorHeap = device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC { Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV, NumDescriptors: 4096, Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE, NodeMask: 0 })?;
            let sampler = |i: u32, address| D3D12_STATIC_SAMPLER_DESC { Filter: D3D12_FILTER_MIN_MAG_MIP_LINEAR, AddressU: address, AddressV: address, AddressW: address, MaxLOD: f32::MAX, ShaderRegister: i, ..Default::default() };
            let samplers = [sampler(0, D3D12_TEXTURE_ADDRESS_MODE_CLAMP), sampler(1, D3D12_TEXTURE_ADDRESS_MODE_WRAP)];
            let slots = [D3D12_ROOT_PARAMETER { ParameterType: D3D12_ROOT_PARAMETER_TYPE_CBV, Anonymous: D3D12_ROOT_PARAMETER_0 { Descriptor: D3D12_ROOT_DESCRIPTOR::default() }, ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL }];
            let desc = D3D12_ROOT_SIGNATURE_DESC { NumParameters: 1, pParameters: slots.as_ptr(), NumStaticSamplers: 2, pStaticSamplers: samplers.as_ptr(), Flags: D3D12_ROOT_SIGNATURE_FLAG_CBV_SRV_UAV_HEAP_DIRECTLY_INDEXED };
            let mut blob = None;
            D3D12SerializeRootSignature(&desc, D3D_ROOT_SIGNATURE_VERSION_1, &mut blob, None)?;
            let blob = blob.ok_or("no root signature")?;
            let root = device.CreateRootSignature(0, from_raw_parts(blob.GetBufferPointer() as *const u8, blob.GetBufferSize()))?;
            let fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE)?;
            let wait = CreateEventW(None, false, false, PCWSTR::null())?;
            Ok(Gpu { name, device, list, heap, root, queue, pool, fence, wait, ticket: Default::default() })
        }
    }

    /// Run what the list holds, wait for it, and open the list again.
    pub fn flush(&self) -> Result<()> {
        unsafe {
            self.list.Close()?;
            self.queue.ExecuteCommandLists(&[Some(self.list.cast()?)]);
            self.ticket.set(self.ticket.get() + 1);
            self.queue.Signal(&self.fence, self.ticket.get())?;
            if self.fence.GetCompletedValue() < self.ticket.get() {
                self.fence.SetEventOnCompletion(self.ticket.get(), self.wait)?;
                WaitForSingleObject(self.wait, INFINITE);
            }
            self.device.GetDeviceRemovedReason()?;
            self.pool.Reset()?;
            self.list.Reset(&self.pool, None)
        }
    }

    pub fn handle(&self, slot: u32) -> D3D12_CPU_DESCRIPTOR_HANDLE {
        unsafe {
            let step = self.device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
            D3D12_CPU_DESCRIPTOR_HANDLE { ptr: self.heap.GetCPUDescriptorHandleForHeapStart().ptr + (slot * step) as usize }
        }
    }

    pub fn pipe(&self, code: &[u8]) -> Result<ID3D12PipelineState> {
        unsafe { self.device.CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC { pRootSignature: transmute_copy(&self.root), CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr() as *const c_void, BytecodeLength: code.len() }, ..Default::default() }) }
    }

    pub fn buffer(&self, size: u64, kind: D3D12_HEAP_TYPE) -> Result<ID3D12Resource> {
        let (flags, state) = match kind {
            D3D12_HEAP_TYPE_UPLOAD => (D3D12_RESOURCE_FLAG_NONE, D3D12_RESOURCE_STATE_GENERIC_READ),
            D3D12_HEAP_TYPE_READBACK => (D3D12_RESOURCE_FLAG_NONE, D3D12_RESOURCE_STATE_COPY_DEST),
            _ => (D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_COMMON),
        };
        let desc = D3D12_RESOURCE_DESC { Dimension: D3D12_RESOURCE_DIMENSION_BUFFER, Width: size, Height: 1, DepthOrArraySize: 1, MipLevels: 1, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR, Flags: flags, ..Default::default() };
        let mut made: Option<ID3D12Resource> = None;
        unsafe { self.device.CreateCommittedResource(&D3D12_HEAP_PROPERTIES { Type: kind, ..Default::default() }, D3D12_HEAP_FLAG_NONE, &desc, state, None, &mut made)? };
        Ok(made.unwrap())
    }

    /// A buffer on the card with `data` in it.
    pub fn upload<T: Copy>(&self, data: &[T]) -> Result<ID3D12Resource> {
        let size = size_of_val(data);
        let (from, to) = (self.buffer(size as u64, D3D12_HEAP_TYPE_UPLOAD)?, self.buffer(size as u64, D3D12_HEAP_TYPE_DEFAULT)?);
        unsafe {
            let mut at = std::ptr::null_mut();
            from.Map(0, None, Some(&mut at))?;
            std::ptr::copy_nonoverlapping(data.as_ptr() as *const u8, at as *mut u8, size);
            from.Unmap(0, None);
            self.list.CopyBufferRegion(&to, 0, &from, 0, size as u64);
        }
        self.flush()?;
        Ok(to)
    }

    /// One layer of a picture, row after row without the gaps the card wants between them.
    pub fn read(&self, from: &ID3D12Resource, layer: u32, bytes: u32) -> Result<Vec<u8>> {
        unsafe {
            let desc = from.GetDesc();
            let (wide, high) = (desc.Width as u32, desc.Height);
            let pitch = (wide * bytes).next_multiple_of(D3D12_TEXTURE_DATA_PITCH_ALIGNMENT);
            let to = self.buffer(pitch as u64 * high as u64, D3D12_HEAP_TYPE_READBACK)?;
            let spot = D3D12_PLACED_SUBRESOURCE_FOOTPRINT { Offset: 0, Footprint: D3D12_SUBRESOURCE_FOOTPRINT { Format: desc.Format, Width: wide, Height: high, Depth: 1, RowPitch: pitch } };
            let dest = D3D12_TEXTURE_COPY_LOCATION { pResource: transmute_copy(&to), Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT, Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: spot } };
            let src = D3D12_TEXTURE_COPY_LOCATION { pResource: transmute_copy(from), Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX, Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: layer } };
            self.list.ResourceBarrier(&[barrier(from, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_COPY_SOURCE)]);
            self.list.CopyTextureRegion(&dest, 0, 0, 0, &src, None);
            self.list.ResourceBarrier(&[barrier(from, D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_UNORDERED_ACCESS)]);
            self.flush()?;
            let mut at = std::ptr::null_mut();
            to.Map(0, None, Some(&mut at))?;
            let all = from_raw_parts(at as *const u8, pitch as usize * high as usize);
            let out = all.chunks_exact(pitch as usize).flat_map(|r| &r[..(wide * bytes) as usize]).copied().collect();
            to.Unmap(0, None);
            Ok(out)
        }
    }
}
impl Drop for Gpu {
    fn drop(&mut self) {
        unsafe { let _ = CloseHandle(self.wait); }
    }
}

pub fn barrier(of: &ID3D12Resource, from: D3D12_RESOURCE_STATES, to: D3D12_RESOURCE_STATES) -> D3D12_RESOURCE_BARRIER {
    let between = D3D12_RESOURCE_TRANSITION_BARRIER { pResource: unsafe { transmute_copy(of) }, Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES, StateBefore: from, StateAfter: to };
    D3D12_RESOURCE_BARRIER { Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION, Anonymous: D3D12_RESOURCE_BARRIER_0 { Transition: ManuallyDrop::new(between) }, ..Default::default() }
}
/// What was written is there before anybody reads it.
pub fn settle() -> D3D12_RESOURCE_BARRIER {
    D3D12_RESOURCE_BARRIER { Type: D3D12_RESOURCE_BARRIER_TYPE_UAV, Anonymous: D3D12_RESOURCE_BARRIER_0 { UAV: ManuallyDrop::new(D3D12_RESOURCE_UAV_BARRIER { pResource: ManuallyDrop::new(None) }) }, ..Default::default() }
}
