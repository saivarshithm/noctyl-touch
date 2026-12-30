import { defineConfig } from 'astro/config';

// Astro static site: fast by default (ships minimal JS).
export default defineConfig({
  output: 'static',
  server: { port: 4321 }
});
