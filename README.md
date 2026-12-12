# Oper — website

Home, docs and about pages for [Oper](https://github.com/CHELVYN01/oper).
Lives on the `website` branch of the Oper repository, separate from the app on `main`.

Built with [Astro](https://astro.build) — static HTML, docs written in Markdown.

## Develop

```bash
npm install
npm run dev       # http://localhost:4321
npm run build     # output in dist/
npm run preview
```

## Where things are

| Path | What |
|---|---|
| `src/pages/index.astro` | Home |
| `src/pages/about.astro` | About |
| `src/content/docs/*.md` | Docs pages (`order` in the front matter sets the sidebar order) |
| `src/components/Network.astro` | The animated peer-to-peer mesh in the hero |
| `src/config.ts` | Links, version, **donation links** |
| `src/styles/global.css` | Colours, fonts, buttons, motion |

## Deploy (Vercel)

Import the repository in Vercel, set the **production branch** to `website`.
Framework preset: Astro (detected automatically). Build command `npm run build`, output `dist`.

## License

MIT — same as Oper.
