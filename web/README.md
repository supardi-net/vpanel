# vPanel WebUI (`web/`)

> See root documentation: [README.md](../README.md) (**English**) | [README.id.md](../README.id.md) (**Bahasa Indonesia**)

SvelteKit + Svelte 5 (Runes) + Tailwind CSS v4 static SPA for **vPanel**. Built with `@sveltejs/adapter-static` into `web/build/` so `vpaneld` can embed the entire frontend inside a single Rust binary via `rust-embed`.

## Commands

```bash
pnpm install     # Install dependencies
pnpm dev         # Run standalone Mock Mode at http://localhost:5173
pnpm check       # TypeScript & Svelte diagnostics (0 errors, 0 warnings)
pnpm test        # Unit & component tests (Vitest + happy-dom)
pnpm test:e2e    # Headless Chromium E2E tests (Playwright)
pnpm build       # Build static SPA into web/build/
```
