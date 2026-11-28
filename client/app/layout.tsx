import type { Metadata } from "next";
import "./globals.css";

export const metadata: Metadata = {
  title: "Sandbox Manager",
  description:
    "A Windows desktop app for Windows Sandbox profiles and Hyper-V virtual machines. Rust, egui, and SQLite.",
};

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en">
      <body>{children}</body>
    </html>
  );
}
