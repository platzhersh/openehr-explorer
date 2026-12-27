// Astro integration: after the build, turn the rendered docs page into
// `llms-full.txt` (https://llmstxt.org) so assistants can read the whole
// documentation in one fetch. It converts the built `docs.html` (the single
// source of truth) to Markdown with Turndown, so it never drifts from the docs.
import { readdir, readFile, writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import TurndownService from "turndown";

const INTRO = `# openEHR Explorer: full documentation

> openEHR Explorer is a free, open-source desktop app (macOS, Windows, Linux) for browsing, querying and inspecting openEHR CDR instances such as EHRbase, Better Platform and FerroEHR. A Postman alternative built specifically for openEHR. Built with Tauri 2 (Rust) and Vue 3 (TypeScript).

This file is generated from https://openehr-explorer.dev/docs.html at build time, so it matches the published documentation. The release history is left out: see the changelog link at the end. A shorter index is at https://openehr-explorer.dev/llms.txt. Source code and issues: https://github.com/platzhersh/openehr-explorer.
`;

const ESCAPED_PIPE = String.raw`\|`;

const classes = (node) => (node.getAttribute?.("class") ?? "").split(/\s+/);

// Text of a code block, keeping one line per command/comment and <br> breaks.
function codeText(node) {
  if (node.nodeType === 3) return node.nodeValue.replaceAll("\u00a0", " ");
  const name = node.nodeName;
  if (name === "BUTTON" || name === "SVG" || name === "svg") return "";
  if (name === "BR") return "\n";
  const inner = Array.from(node.childNodes).map(codeText).join("");
  const c = classes(node);
  return c.includes("code-line") || c.includes("code-comment") ? `${inner}\n` : inner;
}

export function htmlToLlmsFull(html, site) {
  const main = html.match(/<main class="docs-content"[^>]*>([\s\S]*?)<\/main>/);
  if (!main) throw new Error("llms-full: <main class=\"docs-content\"> not found in docs.html");

  const body = main[1]
    // The changelog is long and changes every release: link to it instead.
    .replace(
      /<section id="changelog"[\s\S]*?<\/section>/,
      `<section><h2>Changelog</h2><p>See <a href="#changelog">the changelog</a> and <a href="https://github.com/platzhersh/openehr-explorer/releases">GitHub Releases</a> for the release history.</p></section>`,
    )
    // Make in-page and relative links absolute so they work outside the site.
    .replaceAll('href="#', `href="${site}/docs.html#`)
    .replace(/href="(?!https?:|mailto:|\/|#)([^"]+)"/g, `href="${site}/$1"`);

  return `${INTRO}\n${toMarkdown(body)}\n`;
}

/** A built guide page as Markdown, or null for a page without guide content. */
export function guideToMarkdown(html, url) {
  const title = html.match(/<h1[^>]*>([\s\S]*?)<\/h1>/);
  const article = html.match(/<article class="guide-content"[^>]*>([\s\S]*?)<\/article>/);
  const description = html.match(/<meta name="description" content="([^"]*)"/);
  if (!title || !article) return null;
  const text = (s) => new TurndownService().turndown(s);
  return {
    title: text(title[1]),
    url,
    description: description ? text(description[1]) : "",
    markdown: toMarkdown(absoluteLinks(article[1], url)),
  };
}

/** Resolve the links and images in `html` against the page they came from. */
function absoluteLinks(html, pageUrl) {
  // Only inside real tags: code samples have their `<` escaped.
  return html.replace(/<(?:a|img)\b[^>]*>/g, (tag) =>
    tag.replace(/\s(href|src)="([^"]*)"/g, (_m, name, value) => ` ${name}="${new URL(value, pageUrl).href}"`),
  );
}

function toMarkdown(body) {
  const td = new TurndownService({ headingStyle: "atx", codeBlockStyle: "fenced", bulletListMarker: "-" });

  td.addRule("headingAnchor", {
    filter: (n) => n.nodeName === "A" && classes(n).includes("heading-anchor"),
    replacement: (content) => content,
  });
  td.remove(["button", "svg", "style", "script"]);
  td.addRule("codeBlock", {
    filter: (n) => n.nodeName === "DIV" && classes(n).includes("code-block"),
    replacement: (_c, n) => {
      // Shell commands render as .code-line spans; AQL and FLAT paths are plain text.
      const lang = n.querySelector(".code-line") ? "bash" : "";
      return `\n\n\`\`\`${lang}\n${codeText(n).trimEnd()}\n\`\`\`\n\n`;
    },
  });
  td.addRule("callout", {
    filter: (n) => n.nodeName === "DIV" && (classes(n).includes("note") || classes(n).includes("warning")),
    replacement: (_c, n) => {
      const title = n.querySelector(".callout-title");
      const titleText = title?.textContent.trim() ?? "";
      title?.remove();
      const text = td.turndown(n.innerHTML).trim().replace(/\n+/g, " ");
      const sep = /[?!.:]$/.test(titleText) ? "" : ":";
      return `\n\n> **${titleText}${sep}** ${text}\n\n`;
    },
  });

  // Tables: always emit a header row (empty when the source has none).
  td.addRule("tableCell", {
    filter: ["th", "td"],
    replacement: (content) => {
      const text = content.split("\n").map((l) => l.trim()).filter(Boolean).join(" ");
      return ` ${text.replaceAll("|", ESCAPED_PIPE)} |`;
    },
  });
  td.addRule("tableRow", {
    filter: "tr",
    replacement: (content, n) => {
      const cells = n.childNodes.length;
      const row = `|${content}\n`;
      const sep = `|${" --- |".repeat(cells)}\n`;
      if (n.parentNode.parentNode.querySelector("tr") !== n) return row;
      const isHeader = Array.from(n.childNodes).every((c) => c.nodeName === "TH");
      return isHeader ? row + sep : `|${" |".repeat(cells)}\n${sep}${row}`;
    },
  });
  td.addRule("tableSection", {
    filter: ["thead", "tbody", "tfoot"],
    replacement: (content) => content,
  });
  td.addRule("table", {
    filter: "table",
    replacement: (content) => `\n\n${content.trim()}\n\n`,
  });

  return tidyOutsideCode(td.turndown(body)).trim();
}

/** Tidy Turndown's spacing, leaving fenced code blocks exactly as written. */
function tidyOutsideCode(markdown) {
  const lines = [];
  let fence = ""; // the backticks that opened the block we are in, if any
  for (const line of markdown.split("\n")) {
    // A fence may be indented inside a list item.
    const marker = line.trimStart().match(/^`{3,}/)?.[0] ?? "";
    if (fence) {
      lines.push(line);
      if (line.trim() === marker && marker.length >= fence.length) fence = "";
      continue;
    }
    fence = marker;
    const tidy = line.replace(/^( *)- {3}/, "$1- "); // Turndown pads bullets to 4 columns
    if (tidy !== "" || lines.at(-1) !== "") lines.push(tidy);
  }
  return lines.join("\n");
}

async function readGuides(dir, site) {
  const folder = new URL("guides/", dir);
  let files;
  try {
    files = await readdir(fileURLToPath(folder));
  } catch (error) {
    if (error.code === "ENOENT") return []; // no published guide yet
    throw error;
  }
  const pages = files.filter((f) => f.endsWith(".html")).sort();
  return Promise.all(
    pages.map(async (file) => {
      const guide = guideToMarkdown(await readFile(fileURLToPath(new URL(file, folder)), "utf8"), `${site}/guides/${file}`);
      if (!guide) throw new Error(`llms-full: no guide content found in guides/${file}`);
      return guide;
    }),
  );
}

export default function llmsFull() {
  return {
    name: "llms-full",
    hooks: {
      "astro:build:done": async ({ dir, logger }) => {
        const site = "https://openehr-explorer.dev";
        const html = await readFile(fileURLToPath(new URL("docs.html", dir)), "utf8");
        const guides = await readGuides(dir, site);
        const out =
          htmlToLlmsFull(html, site) +
          guides.map((g) => `\n---\n\n# ${g.title}\n\nSource: ${g.url}\n\n${g.markdown}\n`).join("");
        if (guides.length > 0) {
          const index = new URL("llms.txt", dir);
          const list = guides.map((g) => `- [${g.title}](${g.url}): ${g.description}`).join("\n");
          const current = await readFile(fileURLToPath(index), "utf8");
          await writeFile(fileURLToPath(index), `${current.trimEnd()}\n\n## Guides\n\n${list}\n`);
        }
        await writeFile(fileURLToPath(new URL("llms-full.txt", dir)), out);
        logger.info(`wrote llms-full.txt (${out.length} bytes)`);
      },
    },
  };
}
