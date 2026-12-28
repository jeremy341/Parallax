import type { Metadata } from "next";
import { cookies } from "next/headers";
import type { ReactNode } from "react";
import "./globals.css";

export const metadata: Metadata = {
  title: { default: "Parallax Review", template: "%s - Parallax Review" },
  robots: { index: false, follow: false },
};
// Every page depends on who asks, and needs its own script nonce.
export const dynamic = "force-dynamic";

export default async function RootLayout({ children }: { children: ReactNode }) {
  const theme = (await cookies()).get("theme")?.value;
  return (
    <html lang="en" data-theme={theme === "light" || theme === "dark" ? theme : undefined} suppressHydrationWarning>
      <body>
        {process.env.REVIEW_DEMO === "1" && <p className="hc-demo">Demo: made-up data</p>}
        {children}
      </body>
    </html>
  );
}
