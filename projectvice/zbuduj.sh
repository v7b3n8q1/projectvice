# Builds the launcher (release) and runs its tests, side by side. The build id is the engine's own, so the launcher accepts it as its pair.
cd "$(dirname "$0")/../launcher/src-tauri"; export VODKA_BUILD_ID=bcc6cc1b38b4-20261220075528
(CARGO_TARGET_DIR=target cargo build --release --locked -j 6 > ../../projectvice/build-launcher.log 2>&1; echo "launcher $?") &
(CARGO_TARGET_DIR=target-test cargo test --locked -j 6 > ../../projectvice/test-launcher.log 2>&1; echo "testy $?") &
wait
grep -E '^(error|warning: unused)|test result|FAILED|failed$' ../../projectvice/build-launcher.log ../../projectvice/test-launcher.log | head -40
