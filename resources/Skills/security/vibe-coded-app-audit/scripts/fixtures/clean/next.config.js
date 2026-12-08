const securityHeaders = [
  { key: "Content-Security-Policy", value: "default-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'" },
  { key: "X-Content-Type-Options", value: "nosniff" },
  { key: "Referrer-Policy", value: "strict-origin-when-cross-origin" },
];
module.exports = { async headers() { return [{ source: "/(.*)", headers: securityHeaders }]; } };
