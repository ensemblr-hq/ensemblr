# Rich answers: images, video, link cards and charts, fetched only by the daemon

An answer often concerns something you can see: a receipt, a photo, a chart of the numbers it just added up. Today both apps show the answer's Markdown as text and tables, and an image in it as nothing at all. The owner wants an answer to be as visually helpful as possible, in Concierge first and with charts in Ensemblr too. Pictures from the web carry a privacy risk. A tracking pixel, or a request that reveals a Task ran, is a request the user never chose to make.

## Decision

**The shared Markdown renderer draws them.** `ensemblr-ui`'s renderer draws four things:
- an image as an inline preview that fits the reading column;
- a video as a poster frame, or as a tile with its name and duration, with a play button that opens the system player;
- a link to a video or page host, alone on its line, as a link card;
- a fenced `chart` block as a native chart.

Each app's timeline preset (ADR 0131) decides which of these are on by default. `docs/timeline.md` has the sizes, the chart spec and the table of defaults.

**The UI never fetches anything.** Every picture reaches the renderer as a file the daemon resolved, and the daemon owns the rules (ADR 0002, 0003):
- A local file shows only when it is in the Task's Folders or Outputs.
- A remote URL is fetched only under *Load images from the web*, a setting that is on by default for `https` only. The daemon sends no cookies and no referrer, takes at most 10 MB of an image content type, and caches the result per Task.
- Anything the daemon doesn't fetch shows a placeholder. It names the host and offers *Load image*, which asks the daemon to fetch that one image once.
- Link cards' titles and thumbnails come the same way.

**A chart is a small spec, drawn natively.** The spec is a subset of Vega-Lite:
- `bar`, `line`, `area` and `point` marks, with inline data;
- `x` and `y` encodings with titles and a unit, and an optional `color` series;
- at most 1,000 points.

It is drawn in GPUI in the theme's colour-blind-safe chart palette. *View data* shows the data as a table, and *Copy* copies it. A spec that doesn't parse shows as its code block with "Couldn't draw this chart." under it, and never panics.

The parser and the layout arithmetic live in a crate with no GPUI, so Concierge's Published copy draws the same chart as an SVG. The Published copy also shows its local images, from the bytes published with it, and shows remote images only as links.

**The agents are told the format exists.** Each daemon adds one line about the `chart` block to the extra system prompt it already gives a Task. ADR 0001 allows that prompt. Nothing narrows where Claude Code, Codex or Pi read their settings.

## Considered options

- **Let the UI load remote images as a web view would.** That is a request to any host, from any answer, without the user choosing it. It also puts behaviour in the UI that belongs in the daemon.
- **Embed a video player.** GPUI has none, and the system player already plays every format the user has.
- **Render charts from full Vega-Lite or as images an agent produces.** Full Vega-Lite needs a JavaScript runtime. An agent's PNG ignores the theme and can't show its data.

## Consequences

- An answer about pictures shows them, and an answer about numbers can show a chart that reads in both themes and in every colour-blind palette.
- No answer makes a network request on its own. Remote pictures are fetched once by the daemon, over `https`, under a setting the user can turn off.
- The chart spec is a contract with the agents. Widening it means changing the parser, the instructions line and `docs/timeline.md` together.
