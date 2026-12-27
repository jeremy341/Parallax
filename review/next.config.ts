import type { NextConfig } from "next";

const server = (process.env.PARALLAX_SERVER_URL || "http://127.0.0.1:8787").replace(/\/+$/, "");
const allowed = (process.env.REVIEW_ALLOWED_ORIGINS || "").split(",").map((s) => s.trim()).filter(Boolean);

const config: NextConfig = {
  basePath: "/review",
  output: "standalone",
  poweredByHeader: false,
  // No image endpoint: the desk fetches and keeps no picture of anybody.
  images: { unoptimized: true },
  devIndicators: false,
  agentRules: false,
  turbopack: { root: __dirname },
  // Next checks a server action's Origin against X-Forwarded-Host, which the Rust server sets. This list is for other proxies.
  experimental: allowed.length ? { serverActions: { allowedOrigins: allowed } } : {},
  // In dev there is no Rust server in front, so sign-in and pictures are passed through to it.
  async rewrites() {
    if (process.env.NODE_ENV !== "development") return [];
    return ["api", "auth", "mock-auth"].map((root) => ({
      source: `/${root}/:path*`,
      destination: `${server}/${root}/:path*`,
      basePath: false as const,
    }));
  },
};

export default config;
