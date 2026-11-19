#!/usr/bin/env bash
# 在 Linux 上交叉编译 Windows 开发版（用于在虚拟机里热测）
#
#   ./scripts/build-windows-dev.sh
#
# 产物：src-tauri/target/x86_64-pc-windows-msvc/debug/icnana.exe
# 同时会拷贝一份到 ~/vms/share/dl/dev.exe，供虚拟机从
# http://10.0.2.2:8000/dl/dev.exe 下载。
#
# 说明：
#  - dev 版把 devUrl 指向宿主机的 Vite（10.0.2.2 是 QEMU 用户网络里的宿主机），
#    所以前端改动在虚拟机窗口里是热更新的，只有改 Rust 才需要重跑本脚本。
#  - -crt-static 把 MSVC 运行库静态链接进 exe，否则虚拟机里会缺 VCRUNTIME140_1.dll。
#  - boring-sys2（rquest 的依赖）交叉编译时要 NASM，放在 .cargo-home/bin 里。
set -euo pipefail

cd "$(dirname "$0")/.."
ROOT=$(pwd)

export CARGO_HOME="${CARGO_HOME:-$ROOT/.cargo-home}"
# MSVC SDK 缓存放在仓库外，别让它进文件树（1.2G，还有自引用符号链接会搞崩 Vite 监听）
export XWIN_CACHE_DIR="${XWIN_CACHE_DIR:-$HOME/.cache/xwin}"
export PATH="$CARGO_HOME/bin:$PATH"

# 静态链接 CRT
case " ${RUSTFLAGS:-} " in
  *" -C target-feature="*) ;;
  *) export RUSTFLAGS="${RUSTFLAGS:-} -C target-feature=+crt-static" ;;
esac

# 前端指向宿主机的 Vite
DEV_URL="${DEV_URL:-http://10.0.2.2:1420}"
export TAURI_CONFIG="{\"build\":{\"devUrl\":\"$DEV_URL\"}}"

echo "→ CARGO_HOME   $CARGO_HOME"
echo "→ XWIN_CACHE   $XWIN_CACHE_DIR"
echo "→ devUrl       $DEV_URL"

cd src-tauri
cargo xwin build --target x86_64-pc-windows-msvc --bin icnana "$@"

EXE="target/x86_64-pc-windows-msvc/debug/icnana.exe"
ls -lh "$EXE"

SHARE="$HOME/vms/share/dl"
if [ -d "$SHARE" ]; then
  cp "$EXE" "$SHARE/dev.exe"
  echo "→ 已更新 $SHARE/dev.exe"
  echo "  虚拟机里下载: http://10.0.2.2:8000/dl/dev.exe"
else
  echo "→ 没找到 $SHARE，跳过拷贝"
fi
