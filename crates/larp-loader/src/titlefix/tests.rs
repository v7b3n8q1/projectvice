use super::*;

/// The title's program as the system would lay it out in memory, at an address of ours, or none without
/// `PV_TITLE_EXE` (the game's file is never in the source).
fn title() -> Option<(mem::Mapping, usize)> {
    let file = std::fs::read(std::env::var_os("PV_TITLE_EXE")?).expect("PV_TITLE_EXE names the title's program");
    let u16_at = |at: usize| usize::from(u16::from_le_bytes(file[at..at + 2].try_into().unwrap()));
    let u32_at = |at: usize| u32::from_le_bytes(file[at..at + 4].try_into().unwrap()) as usize;
    let pe = u32_at(0x3c);
    let size = u32_at(pe + 24 + 56);
    let mut image = mem::Mapping::anonymous(size, mem::Access::ReadWrite).unwrap();
    let first = pe + 24 + u16_at(pe + 20);
    for section in (0..u16_at(pe + 6)).map(|i| first + 40 * i) {
        let (len, at, stored, from) = (u32_at(section + 8), u32_at(section + 12), u32_at(section + 16), u32_at(section + 20));
        let len = stored.min(len.max(1).next_multiple_of(0x1000)).min(size - at);
        image[at..at + len].copy_from_slice(&file[from..from + len]);
    }
    Some((image, size))
}

#[test]
fn the_switch_leaves_all_or_some_out() {
    assert!(wanted(None, "scene_pool"));
    assert!(wanted(Some("1"), "scene_pool"));
    assert!(!wanted(Some("0"), "scene_pool"));
    assert!(!wanted(Some("-event_pool, -scene_pool"), "scene_pool"));
    assert!(wanted(Some("-event_pool"), "scene_pool"));
}

#[test]
fn a_group_that_does_not_match_changes_nothing() {
    let mut code = mem::Mapping::anonymous(0x1000, mem::Access::ReadWrite).unwrap();
    code[..16].fill(0x90);
    let base = code.as_ptr() as usize;
    let entries = [replace::Entry { name: "right", at: base, expected: &[0x90; 8], with: 1 }];
    let calls = [replace::Call { name: "wrong", at: base + 8, expected: [0xe8, 0, 0, 0, 0], with: 1 }];
    // SAFETY: the test's own page, which nothing runs.
    assert!(unsafe { replace::replace_all(&entries, &calls) }.is_err());
    assert_eq!(code[..16], [0x90; 16]);
}

#[test]
fn a_replaced_function_and_a_stub_run() {
    extern "win64" fn seven() -> u64 {
        7
    }
    // The function: `mov eax, 1; ret; int3 ...`, and one that calls it: `sub rsp, 0x28; call; add rsp, 0x28; ret`.
    let mut code = mem::Mapping::anonymous(0x1000, mem::Access::ReadWrite).unwrap();
    code[..8].copy_from_slice(&[0xb8, 1, 0, 0, 0, 0xc3, 0xcc, 0xcc]);
    code[0x40..0x4e].copy_from_slice(&[0x48, 0x83, 0xec, 0x28, 0xe8, 0xb7, 0xff, 0xff, 0xff, 0x48, 0x83, 0xc4, 0x28, 0xc3]);
    code.protect(0..0x1000, mem::Access::ReadExecute).unwrap();
    let base = code.as_ptr() as usize;
    // SAFETY: the test's own code, run by this thread alone.
    unsafe {
        let calls: extern "win64" fn() -> u64 = std::mem::transmute(base + 0x40);
        assert_eq!(calls(), 1);
        detour::call_stub(base + 0x44, &[0xe8, 0xb7, 0xff, 0xff, 0xff], &[0xb8, 3, 0, 0, 0, 0xc3]).unwrap();
        assert_eq!(calls(), 3);
        detour::restore_bytes(base + 0x44, &[0xe8, 0xb7, 0xff, 0xff, 0xff]).unwrap();
        replace::replace("one", base, &[0xb8, 1, 0, 0, 0, 0xc3], seven as *const () as usize).unwrap();
        assert_eq!(calls(), 7);
    }
}

#[test]
fn tenths_of_the_constants_heap() {
    assert_eq!(constants::tenths(100, 100), 10);
    assert_eq!(constants::tenths(39, 100), 3);
    assert_eq!(constants::tenths(5, 100), 0);
    assert_eq!(constants::tenths(0, 0), 0);
}

/// Every fix finds its places in the game's own program and goes in, all of them together. Run it with
/// `PV_TITLE_EXE=<the game's exe> cargo test -p larp-loader titlefix -- --ignored`.
#[test]
#[ignore = "needs the title's program"]
fn all_go_into_the_title() {
    let (image, size) = title().expect("PV_TITLE_EXE is not set");
    let base = image.as_ptr() as usize;
    let before = image.to_vec();
    for (name, fix) in FIXES {
        // SAFETY: a copy of the image that nothing runs.
        assert!(unsafe { fix(base, size) }, "{name} did not go in");
    }
    // SAFETY: the same.
    unsafe {
        assert_eq!(fog::at(base, size), Patched::Done);
        assert_eq!(ray_room::at(base, size), Patched::Done);
    }
    let changed = image.iter().zip(&before).filter(|(now, then)| now != then).count();
    println!("{changed} bytes of the title changed");
    assert!((300..3000).contains(&changed), "{changed}");
}
