//! What a form of the same arithmetic costs the card, without the title: every `*.dxil` compute program of a folder
//! (`LARP_BENCH_DIR`; each with its root signature inside, a raw UAV as root parameter 0) runs in turns, and the least
//! and the middle time of each are printed, with the size of what the driver compiled it to.

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::Interface;

#[test]
#[ignore = "needs a card and a folder of compute programs (LARP_BENCH_DIR)"]
fn what_each_program_of_a_folder_costs_the_card() {
    let device = crate::host::host().unwrap().device.clone();
    let device: ID3D12Device = Interface::cast(&device).unwrap();
    let mut files: Vec<_> = std::fs::read_dir(std::env::var("LARP_BENCH_DIR").unwrap())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "dxil"))
        .collect();
    files.sort();
    unsafe {
        let buffer = |size: u64, kind, flags, state| {
            let heap = D3D12_HEAP_PROPERTIES { Type: kind, ..Default::default() };
            let desc = D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
                Width: size,
                Height: 1,
                DepthOrArraySize: 1,
                MipLevels: 1,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
                Flags: flags,
                ..Default::default()
            };
            let mut out: Option<ID3D12Resource> = None;
            device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, state, None, &mut out).unwrap();
            out.unwrap()
        };
        let uav = D3D12_RESOURCE_STATE_UNORDERED_ACCESS;
        let data = buffer(4 << 20, D3D12_HEAP_TYPE_DEFAULT, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS, uav);
        let times = buffer(16, D3D12_HEAP_TYPE_READBACK, D3D12_RESOURCE_FLAG_NONE, D3D12_RESOURCE_STATE_COPY_DEST);
        let kind = D3D12_COMMAND_LIST_TYPE_DIRECT;
        let queue: ID3D12CommandQueue =
            device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: kind, ..Default::default() }).unwrap();
        let allocator: ID3D12CommandAllocator = device.CreateCommandAllocator(kind).unwrap();
        let list: ID3D12GraphicsCommandList = device.CreateCommandList(0, kind, &allocator, None).unwrap();
        let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
        let mut queries: Option<ID3D12QueryHeap> = None;
        let desc = D3D12_QUERY_HEAP_DESC { Type: D3D12_QUERY_HEAP_TYPE_TIMESTAMP, Count: 2, NodeMask: 0 };
        device.CreateQueryHeap(&desc, &mut queries).unwrap();
        let queries = queries.unwrap();
        let tick = 1000.0 / queue.GetTimestampFrequency().unwrap() as f64;
        let programs: Vec<_> = files
            .iter()
            .map(|file| {
                let code = std::fs::read(file).unwrap();
                let root: ID3D12RootSignature = device.CreateRootSignature(0, &code).unwrap();
                let desc = D3D12_COMPUTE_PIPELINE_STATE_DESC {
                    pRootSignature: std::mem::transmute_copy(&root),
                    CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
                    ..Default::default()
                };
                let state: ID3D12PipelineState = device.CreateComputePipelineState(&desc).unwrap();
                let compiled = state.GetCachedBlob().map_or(0, |blob| {
                    let bytes = std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize());
                    let _ = std::fs::write(file.with_extension("card"), bytes);
                    bytes.len()
                });
                (root, state, code.len(), compiled)
            })
            .collect();
        let mut found = vec![Vec::new(); programs.len()];
        // (the first rounds wake the card up)
        for round in 0..40 {
            for (k, (root, state, ..)) in programs.iter().enumerate() {
                list.SetPipelineState(state);
                list.SetComputeRootSignature(root);
                list.SetComputeRootUnorderedAccessView(0, data.GetGPUVirtualAddress());
                list.EndQuery(&queries, D3D12_QUERY_TYPE_TIMESTAMP, 0);
                list.Dispatch(1024, 1, 1);
                list.EndQuery(&queries, D3D12_QUERY_TYPE_TIMESTAMP, 1);
                list.ResolveQueryData(&queries, D3D12_QUERY_TYPE_TIMESTAMP, 0, 2, &times, 0);
                list.Close().unwrap();
                queue.ExecuteCommandLists(&[Some(Interface::cast(&list).unwrap())]);
                let until = fence.GetCompletedValue() + 1;
                queue.Signal(&fence, until).unwrap();
                while fence.GetCompletedValue() < until {
                    std::thread::yield_now();
                }
                let mut at = std::ptr::null_mut();
                times.Map(0, None, Some(&mut at)).unwrap();
                let read = std::slice::from_raw_parts(at.cast::<u64>(), 2);
                if round >= 10 {
                    found[k].push((read[1] - read[0]) as f64 * tick);
                }
                times.Unmap(0, None);
                allocator.Reset().unwrap();
                list.Reset(&allocator, None).unwrap();
            }
        }
        for ((file, times), (_, _, size, compiled)) in files.iter().zip(&mut found).zip(&programs) {
            times.sort_by(f64::total_cmp);
            let name = file.file_stem().unwrap().to_string_lossy();
            println!("  {name}: least {:.3} ms, middle {:.3} ms, {size} bytes, compiled {compiled}", times[0], times[times.len() / 2]);
        }
    }
}
