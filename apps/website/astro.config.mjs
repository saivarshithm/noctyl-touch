import { defineConfig } from 'astro/config';

// Astro static site: fast by default (ships minimal JS).
export default defineConfig({
  site: 'https://saivarshithm.dev',
  base: '/noctyl-touch/',
  trailingSlash: 'always',
  output: 'static',
  server: { port: 4321 }
});
