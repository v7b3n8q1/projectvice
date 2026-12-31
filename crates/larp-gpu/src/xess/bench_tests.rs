//! What Intel's upscaler costs the card from 1120x624 to 1920x1080, without the title (`LARP_XESS_PATH` set).

use super::*;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

#[test]
#[ignore = "needs a card and Intel's library (LARP_XESS_PATH)"]
fn what_upscaling_costs_the_card() {
    println!("{}", prepare().unwrap());
    let api = API.get().unwrap();
    let device = crate::host::host().unwrap().device.clone();
    let device: ID3D12Device = Interface::cast(&device).unwrap();
    let (render, output) = ([1120u32, 624u32], [1920u32, 1080u32]);
    let make = |size: [u32; 2], format: DXGI_FORMAT, flags: D3D12_RESOURCE_FLAGS, state: D3D12_RESOURCE_STATES| {
        let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Width: u64::from(size[0]),
            Height: size[1],
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: format,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Flags: flags,
            ..Default::default()
        };
        let mut out: Option<ID3D12Resource> = None;
        unsafe { device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, state, None, &mut out) }.unwrap();
        out.unwrap()
    };
    let read = D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE;
    let color = make(render, DXGI_FORMAT_R16G16B16A16_FLOAT, D3D12_RESOURCE_FLAG_NONE, read);
    let depth = make(render, DXGI_FORMAT_R32_FLOAT, D3D12_RESOURCE_FLAG_NONE, read);
    let vectors = make(render, DXGI_FORMAT_R16G16_FLOAT, D3D12_RESOURCE_FLAG_NONE, read);
    let unordered = D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS;
    let out = make(output, DXGI_FORMAT_R16G16B16A16_FLOAT, unordered, D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
    unsafe {
        let kind = D3D12_COMMAND_LIST_TYPE_DIRECT;
        let queue: ID3D12CommandQueue =
            device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: kind, ..Default::default() }).unwrap();
        let allocator: ID3D12CommandAllocator = device.CreateCommandAllocator(kind).unwrap();
        let list: ID3D12GraphicsCommandList = device.CreateCommandList(0, kind, &allocator, None).unwrap();
        let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
        for (name, quality) in [("performance", 101), ("balanced", 102), ("quality", 103)] {
            let mut context: Handle = std::ptr::null_mut();
            assert_eq!((api.create)(device.as_raw(), &mut context), SUCCESS);
            let params = InitParams {
                output,
                quality,
                flags: INVERTED_DEPTH | ENABLE_AUTOEXPOSURE,
                creation_node_mask: 1,
                visible_node_mask: 1,
                temp_buffer_heap: std::ptr::null_mut(),
                buffer_heap_offset: 0,
                temp_texture_heap: std::ptr::null_mut(),
                texture_heap_offset: 0,
                pipeline_library: std::ptr::null_mut(),
            };
            assert!((api.init)(context, &params) >= SUCCESS);
            let mut ms = 0.0;
            for round in 0..4u64 {
                for _ in 0..40 {
                    let params = ExecuteParams {
                        color: color.as_raw(),
                        velocity: vectors.as_raw(),
                        depth: depth.as_raw(),
                        exposure_scale: std::ptr::null_mut(),
                        responsive_mask: std::ptr::null_mut(),
                        output: out.as_raw(),
                        jitter: [0.0; 2],
                        exposure: 1.0,
                        reset_history: 0,
                        input: render,
                        color_base: [0; 2],
                        velocity_base: [0; 2],
                        depth_base: [0; 2],
                        responsive_mask_base: [0; 2],
                        reserved0: [0; 2],
                        output_base: [0; 2],
                        descriptor_heap: std::ptr::null_mut(),
                        descriptor_heap_offset: 0,
                    };
                    let code = (api.execute)(context, list.as_raw(), &params);
                    assert!(code >= SUCCESS, "{name}: {}", result_name(code));
                }
                list.Close().unwrap();
                let started = std::time::Instant::now();
                queue.ExecuteCommandLists(&[Some(Interface::cast(&list).unwrap())]);
                let until = fence.GetCompletedValue() + 1;
                queue.Signal(&fence, until).unwrap();
                while fence.GetCompletedValue() < until {
                    std::thread::yield_now();
                }
                if round == 3 {
                    ms = started.elapsed().as_secs_f64() * 1000.0 / 40.0;
                }
                allocator.Reset().unwrap();
                list.Reset(&allocator, None).unwrap();
            }
            println!("  XeSS {name}: {ms:.2} ms a frame");
            (api.destroy)(context);
        }
    }
}
