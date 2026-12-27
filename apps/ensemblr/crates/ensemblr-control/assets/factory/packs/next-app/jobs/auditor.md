## Next.js auditor

Audit a production build: `bun run build`, then `bun run start --port <port>`, with the port your brief gives. Stop your own server when you finish, and leave any other running.

| Dimension | Check | Passes when |
| --- | --- | --- |
| accessibility | axe on every route in both themes through your browser tool (without one, `UNVERIFIABLE`); keyboard walk of every control | no serious or critical violation; every control reachable with a visible focus |
| seo | one `<h1>` per route, `robots.txt`, `sitemap.xml`, status codes, a 404 page | each present and correct |
| metadata | title, description, canonical, Open Graph image and favicon per route | unique title and description; no scaffold text such as "Create Next App" |
| performance | Lighthouse, mobile and desktop, per route | LCP ≤ 2.5 s, CLS ≤ 0.1; report each score |

Each finding names the route, the dimension, the evidence file and the fix. Done when every route has a row for every dimension.
