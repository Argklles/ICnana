import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// @ts-expect-error process is a nodejs global
const host = process.env.TAURI_DEV_HOST;

// https://vite.dev/config/
export default defineConfig(async () => ({
  plugins: [react()],

  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  //
  // 1. prevent Vite from obscuring rust errors
  clearScreen: false,
  // 2. tauri expects a fixed port, fail if that port is not available
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      // 有些文件系统（容器 overlay / 某些挂载）上 inotify 事件会丢，
      // 表现就是「改了文件但 dev server 还喂旧代码」。用轮询换确定性，
      // 只监听 frontend 源码，开销可以忽略。
      usePolling: true,
      interval: 300,
      // 只监听前端源码。下面这些目录都跟前端无关，但体积大 / 一直在写：
      //  - src-tauri        Rust 工程（含 target，几万个文件）
      //  - .cargo-home      cargo 缓存；xwin 里的 MSVC SDK 有自引用符号链接，
      //                     跟着遍历会 ELOOP 直接把 dev server 搞崩
      //  - .devdata         WebKit 缓存，运行时会一直写
      //  - .toolchain      解压出来的编译器
      //  - workspace        题目数据（跑评测会写入）
      //  - public/monaco    启动脚本拷贝的 16MB Monaco 资源
      ignored: [
        "**/src-tauri/**",
        "**/.cargo-home/**",
        "**/.devdata/**",
        "**/.toolchain/**",
        "**/workspace/**",
        "**/public/monaco/**",
        "**/.scratch/**",
      ],
    },
  },
}));
