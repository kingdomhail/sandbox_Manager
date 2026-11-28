import type { Metadata } from "next";
import localFont from "next/font/local";
import "./globals.css";

const inter = localFont({
  src: [
    { path: "../../assets/fonts/Inter-Regular.ttf", weight: "400", style: "normal" },
    { path: "../../assets/fonts/Inter-SemiBold.ttf", weight: "600", style: "normal" },
  ],
  display: "swap",
});

export const metadata: Metadata = {
  title: "Sandbox Manager",
  description:
    "A Windows desktop app for Windows Sandbox profiles and Hyper-V virtual machines. Stop keeps saved files. Delete is a separate action.",
};

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en">
      <body className={inter.className}>{children}</body>
    </html>
  );
}
