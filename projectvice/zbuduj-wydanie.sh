# Engine and launcher for a release: x86-64-v3, fat LTO, and no path of this PC in either (they hold the user name).
#   zbuduj-wydanie.sh silnik | launcher
cd "$(dirname "$0")/.."; W=$(pwd -W | tr / '\\'); H=$(cygpath -w "$HOME"); export PV_RELEASE=1 VODKA_BUILD_ID=bcc6cc1b38b4-20261220075528
MAP="--remap-path-prefix=$W=projectvice --remap-path-prefix=$H\\.cargo=cargo --remap-path-prefix=$H\\.rustup=rustup --remap-path-prefix=$H=home -C link-arg=/PDBALTPATH:%_PDB%"
export CFLAGS="/d1trimfile:$W\\" CXXFLAGS="/d1trimfile:$W\\"
if [ "$1" = silnik ]; then
  export RUSTFLAGS="-C target-cpu=x86-64-v3 $MAP" CARGO_PROFILE_RELEASE_LTO=fat CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 DXC='C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe' CARGO_TARGET_DIR=target-wydanie
  cargo build --release --locked -p larp -j "${2:-9}" > projectvice/build-silnik.log 2>&1; echo "silnik $?"; tail -1 projectvice/build-silnik.log; F=target-wydanie/release/vodka.exe
else
  export RUSTFLAGS="$MAP" CARGO_TARGET_DIR=target-wydanie; cd launcher/src-tauri
  cargo build --release --locked -j "${2:-9}" > ../../projectvice/build-launcher.log 2>&1; echo "launcher $?"; tail -1 ../../projectvice/build-launcher.log; F=target-wydanie/release/larp-launcher.exe
fi
node -e "const b=require('fs').readFileSync(process.argv[1]),u=process.argv[2].toLowerCase();for(const [n,s] of [['ansi',b.toString('latin1')],['utf16',b.toString('latin1').replaceAll('\0','')]])console.log(n,'nazwa uzytkownika:',s.toLowerCase().split(u).length-1)" "$F" "$(basename "$HOME")"
