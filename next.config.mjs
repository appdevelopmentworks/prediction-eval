/** @type {import('next').NextConfig} */
const nextConfig = {
  // Tauri はビルド済み静的ファイルを配信するため static export を使う
  output: "export",
  // 静的書き出しでは Next の画像最適化サーバが使えない
  images: { unoptimized: true },
  // out/page/index.html のようにディレクトリ index を出力(file:// 配信で安定)
  trailingSlash: true,
};

export default nextConfig;
