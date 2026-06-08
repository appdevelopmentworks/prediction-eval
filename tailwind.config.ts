import type { Config } from "tailwindcss";

// 暗系の金融ダッシュボード(仕様 §13)を意識したテーマ
const config: Config = {
  content: ["./src/**/*.{ts,tsx,mdx}"],
  theme: {
    extend: {
      colors: {
        bg: "#0b0e14",
        panel: "#141925",
        border: "#222a3a",
        up: "#22c55e",
        down: "#ef4444",
        muted: "#8b95a7",
      },
      fontFamily: {
        mono: ["ui-monospace", "SFMono-Regular", "Menlo", "monospace"],
      },
    },
  },
  plugins: [],
};

export default config;
