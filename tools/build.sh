#!/usr/bin/env bash
# 构建并写入应用清单（asInvoker，程序启动时自提权）。
# 用法: source tools/env.sh && tools/build.sh [debug|release]
set -euo pipefail
cd "$(dirname "$0")/.."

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
