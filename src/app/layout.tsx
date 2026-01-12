import type { Metadata } from "next";
import "./globals.css";

export const metadata: Metadata = {
  title: "Project Recall",
  description: "Local AI-powered screen memory",
};

export default function RootLayout({
  children,
}: Readonly<{
  children: React.ReactNode;
}>) {
  return (
    <html lang="en">
      <body>{children}</body>
    </html>
  );
}