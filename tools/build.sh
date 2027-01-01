#!/usr/bin/env bash
# 构建并写入应用清单（asInvoker，程序启动时自提权）。
# 用法: source tools/env.sh && tools/build.sh [debug|release]
set -euo pipefail
cd "$(dirname "$0")/.."

# Git Bash 会把 /usr/bin 放在 PATH 最前面，其中的 coreutils `link` 会遮蔽 MSVC 的
# link.exe，导致 Rust 在 Git Bash 中链接失败。显式指定 MSVC 链接器（仅当存在时）。
if [ -z "${CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER:-}" ] \
  && [ -n "${VCToolsInstallDir:-}" ] \
  && command -v cygpath >/dev/null 2>&1; then
  msvc_link="$(cygpath -u "$VCToolsInstallDir")bin/Hostx64/x64/link.exe"
  if [ -x "$msvc_link" ]; then
    export CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER="$(cygpath -w "$msvc_link")"
  fi
fi

# 先构建辅助程序并同步到内置资产，再编译工具箱以嵌入最新版本。
cargo build --manifest-path helper/CitlaliHelper/Cargo.toml --release
cp helper/CitlaliHelper/target/release/CitlaliHelper.exe assets/content_delivery/CitlaliHelper.exe

profile="${1:-debug}"
case "$profile" in
  debug)
    cargo build
    exe="target/debug/CitlaliToolbox.exe"
    ;;
  release)
    cargo build --release
    exe="target/release/CitlaliToolbox.exe"
    ;;
  *)
    echo "用法: tools/build.sh [debug|release]" >&2
    exit 2
    ;;
esac

powershell -NoProfile -ExecutionPolicy Bypass -File tools/patch-manifest.ps1 -Exe "$exe"
