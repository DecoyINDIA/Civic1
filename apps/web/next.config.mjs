/** @type {import('next').NextConfig} */
const nextConfig = {
  experimental: {
    externalDir: true,
  },
  async rewrites() {
    const apiInternal = process.env.CIVIC1_API_INTERNAL_URL || "http://127.0.0.1:8080";
    return [
      {
        source: "/api/v1/:path*",
        destination: `${apiInternal}/v1/:path*`,
      },
    ];
  },
};

export default nextConfig;
