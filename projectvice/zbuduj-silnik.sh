# The engine, by scripts/build-release.ps1's recipe (x86-64-v3, fat LTO, one codegen unit) and with the installed build's id.
cd "$(dirname "$0")/.."; export RUSTFLAGS='-C target-cpu=x86-64-v3' CARGO_PROFILE_RELEASE_LTO=fat CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 VODKA_BUILD_ID=bcc6cc1b38b4-20261220075528
export DXC='C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe'
cargo build --release --locked -p larp --target x86_64-pc-windows-msvc -j 9 > projectvice/build-silnik.log 2>&1; echo "silnik $?"; grep -E '^error|warning: .*generated|Finished' projectvice/build-silnik.log | tail -5
