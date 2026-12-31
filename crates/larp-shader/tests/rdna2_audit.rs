//! The translator over a folder of the title's shaders (`LARP_AUDIT_DIR`, `*.dxbc`), as for an RX 6000 card: each is
//! translated and given to Microsoft's validator (`LARP_DXIL`), and a line `<name> <bytes> <answer>` goes to
//! `LARP_AUDIT_OUT`. Run with the switches of a change on and off, two such files show what it does.

use std::io::Write;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use larp_shader::emit;

#[test]
#[ignore = "needs a folder of the title's shaders (LARP_AUDIT_DIR) and dxil.dll (LARP_DXIL)"]
fn every_shader_of_a_folder_as_on_an_rx_6000() {
    emit::set_host_amd(true);
    emit::set_host_rdna2(true);
    emit::set_host_max_wave(64);
    let dir = std::env::var("LARP_AUDIT_DIR").expect("LARP_AUDIT_DIR");
    let mut files: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    files.sort();
    let next = AtomicUsize::new(0);
    let lines = Mutex::new(Vec::new());
    let threads = std::env::var("LARP_AUDIT_THREADS").ok().and_then(|v| v.parse().ok()).unwrap_or(8);
    std::thread::scope(|s| {
        for _ in 0..threads {
            std::thread::Builder::new()
                .stack_size(64 << 20)
                .spawn_scoped(s, || {
                    let path = emit::validator::Validator::default_path();
                    let mut validator = emit::validator::Validator::load(path.as_deref()).expect("dxil.dll");
                    let mut mine = Vec::new();
                    while let Some(file) = files.get(next.fetch_add(1, Relaxed)) {
                        let bytes = std::fs::read(file).unwrap();
                        let made = std::panic::catch_unwind(|| emit::translate(&bytes));
                        let (size, answer) = match made {
                            Err(_) => (0, "PANIC".to_owned()),
                            Ok(Err(e)) => (0, format!("refused: {e}")),
                            Ok(Ok(mut host)) => match validator.validate(&mut host.dxil) {
                                Ok(_) => (host.dxil.len(), "ok".to_owned()),
                                Err(e) => (host.dxil.len(), format!("INVALID: {e}")),
                            },
                        };
                        let answer = answer.replace(['\n', '\r'], " ");
                        mine.push(format!("{} {size} {answer}", file.file_stem().unwrap().to_string_lossy()));
                    }
                    lines.lock().unwrap().extend(mine);
                })
                .unwrap();
        }
    });
    let mut lines = lines.into_inner().unwrap();
    lines.sort();
    if let Ok(out) = std::env::var("LARP_AUDIT_OUT") {
        writeln!(std::fs::File::create(out).unwrap(), "{}", lines.join("\n")).unwrap();
    }
    let count = |what: &str| lines.iter().filter(|l| l.contains(what)).count();
    println!("{} shaders: {} valid, {} refused, {} invalid, {} panics", lines.len(), count(" ok"), count("refused:"), count("INVALID"), count("PANIC"));
    assert_eq!((count("INVALID"), count("PANIC")), (0, 0));
}
