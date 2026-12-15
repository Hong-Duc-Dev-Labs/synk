import { defineConfig } from 'vite';
import { svelte, vitePreprocess } from '@sveltejs/vite-plugin-svelte';
import { readFileSync } from 'node:fs';

const pkg = JSON.parse(readFileSync(new URL('./package.json', import.meta.url), 'utf8'));

// Tauri nạp giao diện từ http://localhost:1420 khi chạy dev, từ dist/ khi build
export default defineConfig({
  plugins: [svelte({ preprocess: vitePreprocess() })],
  base: './',
  clearScreen: false,
  // 0.7.3: số phiên bản + giờ build nhúng vào giao diện (trang Giới thiệu); CHANGELOG.md ở thư mục cha
  define: { __APP_VERSION__: JSON.stringify(pkg.version), __BUILD_TIME__: JSON.stringify(new Date().toISOString()) },
  server: { port: 1420, strictPort: true, fs: { allow: ['..'] } },
  build: { outDir: 'dist', target: 'es2022', emptyOutDir: true },
});
