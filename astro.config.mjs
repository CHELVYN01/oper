// @ts-check
import { defineConfig } from 'astro/config';

// Deployed on Vercel. VERCEL_PROJECT_PRODUCTION_URL is set by Vercel at build time;
// change the fallback once a custom domain is attached.
const host = process.env.VERCEL_PROJECT_PRODUCTION_URL ?? 'oper.vercel.app';

export default defineConfig({
  site: `https://${host}`,
  trailingSlash: 'always',
  // Both code themes are emitted; global.css picks the dark one under [data-theme='dark'].
  markdown: { shikiConfig: { themes: { light: 'github-light', dark: 'github-dark' }, defaultColor: 'light' } },
});
