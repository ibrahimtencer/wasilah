#Shared by the build scripts: the build folder, and trimming this project's own output older than three days.
repo=$(cd "$(dirname "$0")/.." && pwd)
build="${WASILAH_BUILD_DIR:-${XDG_CACHE_HOME:-$HOME/.cache}/wasilah/build}"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$build/target}"
mkdir -p "$build"

trim() {
  #deletes files under the given folders older than three days whose path names this project; third-party packages stay
  for folder in "$@"; do
    [ -d "$folder" ] && find "$folder" -path '*[Ww]asilah*' -type f -mtime +3 -delete
  done
  return 0
}

host_bindings() {
  #builds the bridge for this computer and writes the C# and Swift bindings from it
  "$repo/scripts/cargo" build -p wasilah-bridge --lib
  "$repo/scripts/cargo" run -q -p wasilah-bridge --bin uniffi-bindgen -- generate --library "$CARGO_TARGET_DIR/debug/libwasilah_bridge.so" --language swift --out-dir "$build/bindings/swift"
  uniffi-bindgen-cs --library "$CARGO_TARGET_DIR/debug/libwasilah_bridge.so" --out-dir "$build/bindings/cs"
}
