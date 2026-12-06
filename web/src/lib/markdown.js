// Markdown with $…$ / $$…$$ math (KaTeX). `renderMarkdown` is for the trusted model docs;
// `renderNote` is for canvas notes, whose text can come from a shared link: raw HTML is shown
// as text, and links and images may only use http(s), mailto, relative paths or #anchors.
import { Marked } from 'marked';
import katex from 'katex';

/** Replace math by placeholders, run `parse`, put the KaTeX output back. */
function withMath(src, parse) {
  const math = [];
  const stash = (tex, display) => {
    // trust: false (default) disables \href, \url and HTML extensions in TeX.
    math.push(katex.renderToString(tex, { displayMode: display, throwOnError: false, output: 'htmlAndMathml' }));
    return `\u0000M${math.length - 1}\u0000`;
  };
  // Protect inline code from math substitution.
  const code = [];
  let s = String(src ?? '').replace(/\u0000/g, '').replace(/`[^`\n]*`/g, (c) => {
    code.push(c);
    return `\u0000C${code.length - 1}\u0000`;
  });
  s = s.replace(/\$\$([\s\S]+?)\$\$/g, (_, t) => stash(t, true));
  s = s.replace(/\$([^$\n]+?)\$/g, (_, t) => stash(t, false));
  s = s.replace(/\u0000C(\d+)\u0000/g, (_, i) => code[+i]);
  return parse(s).replace(/\u0000M(\d+)\u0000/g, (_, i) => math[+i] ?? '');
}

const docsMarked = new Marked();
/** Trusted Markdown (docs/model/*.md): raw HTML is kept. */
export const renderMarkdown = (src) => withMath(src, (s) => docsMarked.parse(s));

const esc = (s) => String(s ?? '').replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;').replace(/'/g, '&#39;');

/** The URL if it is safe in a note (http, https, mailto, relative, #anchor), else null. */
export function safeUrl(href) {
  const u = String(href ?? '').trim();
  // Control characters and whitespace inside the scheme can hide "javascript:".
  if (!u || /[\u0000-\u001f\u007f]/.test(u)) return null;
  const scheme = u.match(/^([a-z][a-z0-9+.-]*):/i);
  if (!scheme) return u; // relative path, ?query or #anchor
  return ['http', 'https', 'mailto'].includes(scheme[1].toLowerCase()) ? u : null;
}

const noteMarked = new Marked({
  gfm: true,
  breaks: true,
  renderer: {
    html({ text }) {
      return esc(text);
    },
    link({ href, title, tokens }) {
      const inner = this.parser.parseInline(tokens);
      const u = safeUrl(href);
      if (!u) return inner;
      const t = title ? ` title="${esc(title)}"` : '';
      // In-app links (?example=…, #g=…) stay in the tab; others open a new one.
      const ext = /^(https?:|mailto:)/i.test(u) ? ' target="_blank" rel="noopener noreferrer"' : '';
      return `<a href="${esc(u)}"${t}${ext}>${inner}</a>`;
    },
    image({ href, title, text }) {
      const u = safeUrl(href);
      if (!u || /^mailto:/i.test(u)) return esc(text);
      return `<img src="${esc(u)}" alt="${esc(text)}"${title ? ` title="${esc(title)}"` : ''} loading="lazy" />`;
    },
  },
});

/** Untrusted Markdown of a canvas note (see the module comment). */
export const renderNote = (src) => withMath(src, (s) => noteMarked.parse(s));
