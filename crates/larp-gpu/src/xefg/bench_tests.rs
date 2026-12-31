//! What Intel's frame generation costs the card, without the title: a load like a frame's, saved frames of the title
//! (`PV_KLATKI`, one moment's folder: `frame-NN.picture`, `.depth`, `.vectors` at 1920x1080 with a render size of
//! 1120x624) given to its swap chain as [`super::tag`] gives them, and the time a frame takes with generation off, at 2x,
//! 3x and 4x. The card is the limit throughout, so the difference is what generation costs there.
//!
//! `PV_UI` is the interface mode ([`super::UI_MODE_BACKBUFFER_HUDLESS`] by default), `PV_OBCIAZENIE` the load's
//! rounds, `PV_KLATEK` the frames measured. `LARP_XESS_FG=4` and `LARP_XESS_PATH` must be set. A window is shown while
//! it runs.

use super::*;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const SIZE: [u32; 2] = [1920, 1080];
const RENDER: [u32; 2] = [1120, 624];
const RES_UI: u32 = 3;
const LOAD: &str = "RWByteAddressBuffer o : register(u0); cbuffer C : register(b0) { uint rounds; };
[numthreads(8, 8, 1)] void main(uint3 id : SV_DispatchThreadID) {
    float4 x = float4(id.xyz, 1.0) * 0.001;
    for (uint i = 0; i < rounds; ++i) x = frac(x.wxyz * 1.7 + sin(x) * 0.3 + 0.1);
    o.Store(((id.y * 1920 + id.x) & 0xFFFF) * 4, asuint(dot(x, 1.0)));
}";

fn barrier(r: &ID3D12Resource, from: D3D12_RESOURCE_STATES, to: D3D12_RESOURCE_STATES) -> D3D12_RESOURCE_BARRIER {
    crate::host::transition(r, from, to)
}

fn made(device: &ID3D12Device, kind: D3D12_HEAP_TYPE, desc: &D3D12_RESOURCE_DESC, state: D3D12_RESOURCE_STATES) -> ID3D12Resource {
    let heap = D3D12_HEAP_PROPERTIES { Type: kind, ..Default::default() };
    let mut out: Option<ID3D12Resource> = None;
    unsafe { device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, desc, state, None, &mut out) }.unwrap();
    out.unwrap()
}

fn plain(size: u64, flags: D3D12_RESOURCE_FLAGS) -> D3D12_RESOURCE_DESC {
    D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: size,
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        Flags: flags,
        ..Default::default()
    }
}

fn at(texture: &ID3D12Resource) -> D3D12_TEXTURE_COPY_LOCATION {
    D3D12_TEXTURE_COPY_LOCATION {
        pResource: unsafe { std::mem::transmute_copy(texture) },
        Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
    }
}

/// `data` in a texture in `state`, once `list` has run.
fn texture(
    device: &ID3D12Device,
    list: &ID3D12GraphicsCommandList,
    size: [u32; 2],
    format: DXGI_FORMAT,
    data: &[u8],
    state: D3D12_RESOURCE_STATES,
    keep: &mut Vec<ID3D12Resource>,
) -> ID3D12Resource {
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Width: u64::from(size[0]),
        Height: size[1],
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        ..Default::default()
    };
    let to = made(device, D3D12_HEAP_TYPE_DEFAULT, &desc, D3D12_RESOURCE_STATE_COPY_DEST);
    let (mut placed, mut total) = (D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default(), 0u64);
    unsafe {
        device.GetCopyableFootprints(&desc, 0, 1, 0, Some(&mut placed), None, None, Some(&mut total));
        let from = made(device, D3D12_HEAP_TYPE_UPLOAD, &plain(total, D3D12_RESOURCE_FLAG_NONE), D3D12_RESOURCE_STATE_GENERIC_READ);
        let mut p = std::ptr::null_mut();
        from.Map(0, None, Some(&mut p)).unwrap();
        let row = data.len() / size[1] as usize;
        for (y, line) in data.chunks_exact(row).enumerate() {
            std::ptr::copy_nonoverlapping(line.as_ptr(), p.cast::<u8>().add(y * placed.Footprint.RowPitch as usize), row);
        }
        from.Unmap(0, None);
        let source = D3D12_TEXTURE_COPY_LOCATION {
            pResource: std::mem::transmute_copy(&from),
            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: placed },
        };
        list.CopyTextureRegion(&at(&to), 0, 0, 0, &source, None);
        list.ResourceBarrier(&[barrier(&to, D3D12_RESOURCE_STATE_COPY_DEST, state)]);
        keep.push(from);
    }
    to
}

#[test]
#[ignore = "needs a card, Intel's libraries and saved frames (PV_KLATKI, LARP_XESS_FG=4, LARP_XESS_PATH); shows a window"]
fn what_generation_costs_the_card() {
    let number = |name: &str, or: u32| std::env::var(name).ok().and_then(|v| v.trim().parse().ok()).unwrap_or(or);
    let (ui, rounds, count) = (number("PV_UI", UI_MODE_BACKBUFFER_HUDLESS), number("PV_OBCIAZENIE", 260), number("PV_KLATEK", 90));
    let folder = std::path::PathBuf::from(std::env::var_os("PV_KLATKI").expect("PV_KLATKI"));
    let device = crate::host::host().expect("a D3D12 device").device.clone();
    let device: ID3D12Device = Interface::cast(&device).unwrap();
    let api = api().expect("Intel's libraries");
    unsafe {
        let window = CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            windows::core::w!("STATIC"),
            windows::core::w!("XeSS"),
            WS_POPUP,
            // (a small one: the pictures are shrunk into it)
            0,
            0,
            320,
            180,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
        let queue: ID3D12CommandQueue = device
            .CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_DIRECT, ..Default::default() })
            .unwrap();
        let factory: IDXGIFactory2 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0)).unwrap();
        let desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: SIZE[0],
            Height: SIZE[1],
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 3,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
            Scaling: DXGI_SCALING_STRETCH,
            Flags: DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING.0 as u32,
            ..Default::default()
        };
        let (mut xell, mut fg) = (null_mut(), null_mut());
        assert_eq!((api.xell_create)(device.as_raw(), &mut xell), SUCCESS);
        (api.xell_sleep_mode)(xell, &SleepParams { minimum_interval_us: 0, bits: 1 });
        assert_eq!((api.create)(device.as_raw(), &mut fg), SUCCESS);
        let params = InitParams {
            application_swap_chain: null_mut(),
            init_flags: INIT_INVERTED_DEPTH,
            max_interpolated_frames: u32::MAX,
            creation_node_mask: 0,
            visible_node_mask: 0,
            temp_buffer_heap: null_mut(),
            buffer_heap_offset: 0,
            temp_texture_heap: null_mut(),
            texture_heap_offset: 0,
            pipeline_library: null_mut(),
            ui_mode: ui,
        };
        (api.set_logging)(fg, LOG_WARNING, log, null_mut());
        (api.set_latency)(fg, xell);
        let code = (api.init_from_desc)(fg, window, &desc, null(), queue.as_raw(), factory.as_raw(), &params);
        assert_eq!(code, SUCCESS, "interface mode {ui}");
        let mut chain = null_mut();
        assert_eq!((api.swap_chain_ptr)(fg, &IDXGISwapChain4::IID, &mut chain), SUCCESS);
        let chain = IDXGISwapChain4::from_raw(chain);

        // The load, the frames, and lists for three frames in flight.
        let code = crate::host::compile(LOAD, windows::core::s!("main"), windows::core::s!("cs_5_1")).unwrap();
        let params = [
            D3D12_ROOT_PARAMETER { ParameterType: D3D12_ROOT_PARAMETER_TYPE_UAV, ..Default::default() },
            D3D12_ROOT_PARAMETER {
                ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
                Anonymous: D3D12_ROOT_PARAMETER_0 {
                    Constants: D3D12_ROOT_CONSTANTS { ShaderRegister: 0, RegisterSpace: 0, Num32BitValues: 1 },
                },
                ..Default::default()
            },
        ];
        let root = D3D12_ROOT_SIGNATURE_DESC { NumParameters: 2, pParameters: params.as_ptr(), ..Default::default() };
        let mut blob = None;
        D3D12SerializeRootSignature(&root, D3D_ROOT_SIGNATURE_VERSION_1, &mut blob, None).unwrap();
        let blob: windows::Win32::Graphics::Direct3D::ID3DBlob = blob.unwrap();
        let root: ID3D12RootSignature = device
            .CreateRootSignature(0, std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize()))
            .unwrap();
        let pipeline: ID3D12PipelineState = device
            .CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::transmute_copy(&root),
                CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
                ..Default::default()
            })
            .unwrap();
        let sink = made(
            &device,
            D3D12_HEAP_TYPE_DEFAULT,
            &plain(1 << 18, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS),
            D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
        );
        let kind = D3D12_COMMAND_LIST_TYPE_DIRECT;
        let lists: Vec<(ID3D12CommandAllocator, ID3D12GraphicsCommandList)> = (0..3)
            .map(|_| {
                let a: ID3D12CommandAllocator = device.CreateCommandAllocator(kind).unwrap();
                let l: ID3D12GraphicsCommandList = device.CreateCommandList(0, kind, &a, None).unwrap();
                l.Close().unwrap();
                (a, l)
            })
            .collect();
        let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
        let mut value = 0u64;
        let mut landed = [0u64; 3];
        let wait = |until: u64| {
            while fence.GetCompletedValue() < until {
                std::thread::sleep(std::time::Duration::from_micros(200));
            }
        };
        let rest = crate::dlssfg::XEFG_INPUT_STATE;
        let mut keep = Vec::new();
        let (a, l) = &lists[0];
        l.Reset(a, None).unwrap();
        let read = |n: usize, part: &str| std::fs::read(folder.join(format!("frame-{n:02}.{part}"))).unwrap();
        let source = D3D12_RESOURCE_STATE_COPY_SOURCE;
        let frames: Vec<[ID3D12Resource; 3]> = (0..6)
            .map(|n| {
                [
                    texture(&device, l, SIZE, DXGI_FORMAT_R8G8B8A8_UNORM, &read(n, "picture"), source, &mut keep),
                    texture(&device, l, RENDER, DXGI_FORMAT_R32_FLOAT, &read(n, "depth"), rest, &mut keep),
                    texture(&device, l, RENDER, DXGI_FORMAT_R16G16_FLOAT, &read(n, "vectors"), rest, &mut keep),
                ]
            })
            .collect();
        let no_interface = vec![0u8; (SIZE[0] * SIZE[1] * 4) as usize];
        let interface = texture(&device, l, SIZE, DXGI_FORMAT_R8G8B8A8_UNORM, &no_interface, source, &mut keep);
        l.Close().unwrap();
        queue.ExecuteCommandLists(&[Some(Interface::cast(l).unwrap())]);
        value += 1;
        queue.Signal(&fence, value).unwrap();
        wait(value);
        drop(keep);

        let mut id = 0u32;
        let mut enabled = false;
        let mut base = 0.0;
        println!("interface mode {ui}, load {rounds} rounds");
        // Or, with PV_PRZELACZENIA, that many changes between 3x and 2x, each as the engine makes it ([`retune`]).
        let changes = number("PV_PRZELACZENIA", 0);
        let plan: Vec<(u32, u32, u32)> = if changes > 0 {
            (0..changes).map(|n| (2 - n % 2, 0, 5 + n * 7 % 11)).collect()
        } else {
            [0u32, 1, 2, 3, 0].map(|each| (each, 40, count)).to_vec()
        };
        let (mut lost, all) = (0u32, std::time::Instant::now());
        for (each, warm, count) in plan {
            let mut anew = false;
            if each > 0 {
                if changes > 0 && enabled {
                    (api.set_enabled)(fg, 0);
                    enabled = false;
                    anew = true;
                }
                let code = (api.set_interpolated)(fg, each);
                if code != SUCCESS {
                    println!("  {}x refused ({code})", each + 1);
                    continue;
                }
            }
            if enabled != (each > 0) {
                enabled = each > 0;
                (api.set_enabled)(fg, u32::from(enabled));
            }
            let (mut started, mut shown, mut failed) = (std::time::Instant::now(), 0u64, 0u32);
            for n in 0..warm + count {
                if n == warm {
                    started = std::time::Instant::now();
                    shown = 0;
                }
                (api.xell_sleep)(xell, id);
                for marker in [XELL_SIMULATION_START, XELL_SIMULATION_END, XELL_RENDERSUBMIT_START] {
                    (api.xell_marker)(xell, id, marker);
                }
                let slot = id as usize % 3;
                wait(landed[slot]);
                let (a, l) = &lists[slot];
                a.Reset().unwrap();
                l.Reset(a, None).unwrap();
                l.SetComputeRootSignature(&root);
                l.SetPipelineState(&pipeline);
                l.SetComputeRootUnorderedAccessView(0, sink.GetGPUVirtualAddress());
                l.SetComputeRoot32BitConstant(1, rounds, 0);
                l.Dispatch(SIZE[0] / 8, SIZE[1] / 8, 1);
                let [picture, depth, vectors] = &frames[id as usize % 6];
                let back: ID3D12Resource = chain.GetBuffer(chain.GetCurrentBackBufferIndex()).unwrap();
                l.ResourceBarrier(&[barrier(&back, D3D12_RESOURCE_STATE_PRESENT, D3D12_RESOURCE_STATE_COPY_DEST)]);
                l.CopyResource(&back, picture);
                l.ResourceBarrier(&[barrier(&back, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_PRESENT)]);
                if enabled {
                    let tag = |kind: u32, res: &ID3D12Resource, size: [u32; 2], state: D3D12_RESOURCE_STATES| {
                        let data = ResourceData {
                            kind,
                            validity: if kind != RES_HUDLESS_COLOR && shares_inputs() { RV_UNTIL_NEXT_PRESENT } else { RV_ONLY_NOW },
                            base: [0, 0],
                            size,
                            resource: res.as_raw(),
                            incoming_state: state.0,
                        };
                        (api.tag_resource)(fg, l.as_raw(), id, &data)
                    };
                    assert_eq!(tag(RES_DEPTH, depth, RENDER, rest), SUCCESS);
                    assert_eq!(tag(RES_MOTION_VECTOR, vectors, RENDER, rest), SUCCESS);
                    if ui >= 3 {
                        assert_eq!(tag(RES_HUDLESS_COLOR, picture, SIZE, source), SUCCESS);
                    }
                    if matches!(ui, 2 | 3 | 5) {
                        assert_eq!(tag(RES_UI, &interface, SIZE, source), SUCCESS);
                    }
                    let constants = FrameConstants {
                        view: IDENTITY,
                        projection: IDENTITY,
                        jitter: [0.0; 2],
                        motion_scale: [1.0; 2],
                        reset_history: u32::from(n == 0 || anew),
                        frame_render_time: 0.0,
                    };
                    assert_eq!((api.tag_constants)(fg, id, &constants), SUCCESS);
                }
                l.Close().unwrap();
                queue.ExecuteCommandLists(&[Some(Interface::cast(l).unwrap())]);
                value += 1;
                queue.Signal(&fence, value).unwrap();
                landed[slot] = value;
                (api.xell_marker)(xell, id, XELL_RENDERSUBMIT_END);
                (api.set_present_id)(fg, id);
                (api.xell_marker)(xell, id, XELL_PRESENT_START);
                chain.Present(0, DXGI_PRESENT_ALLOW_TEARING).ok().unwrap();
                (api.xell_marker)(xell, id, XELL_PRESENT_END);
                let mut status = PresentStatus::default();
                (api.last_status)(fg, &mut status);
                shown += u64::from(status.frames_presented.max(1));
                failed += u32::from(status.frame_gen_result < 0);
                id += 1;
                anew = false;
                let mut message = MSG::default();
                while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&message);
                }
            }
            device.GetDeviceRemovedReason().expect("the card is still there");
            if changes > 0 {
                lost += failed;
                continue;
            }
            let ms = started.elapsed().as_secs_f64() * 1000.0 / f64::from(count);
            if base == 0.0 {
                base = ms;
            }
            println!(
                "  {}x: {ms:.2} ms a frame, generation {:+.2} ms; {:.2} pictures shown a frame, {failed} failures",
                each + 1,
                ms - base,
                shown as f64 / f64::from(count)
            );
        }
        wait(value);
        if changes > 0 {
            println!("  {changes} changes in {id} frames, {:.0} s: {lost} failures", all.elapsed().as_secs_f64());
        }
        std::process::exit(0);
    }
}
