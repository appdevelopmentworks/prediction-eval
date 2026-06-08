import type { Metadata } from "next";
import "./globals.css";

export const metadata: Metadata = {
  title: "prediction-eval",
  description: "株価方向予想の評価デスクトップアプリ",
};

export default function RootLayout({
  children,
}: {
  children: React.ReactNode;
}) {
  return (
    <html lang="ja">
      <body className="min-h-screen bg-bg text-[#e6e9ef] antialiased">
        {children}
      </body>
    </html>
  );
}
