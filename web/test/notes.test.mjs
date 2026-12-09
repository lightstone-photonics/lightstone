// Canvas notes (layout.notes, Markdown) and links that open a graph (share.js).
import test from 'node:test';
import assert from 'node:assert/strict';
import { renderNote, safeUrl } from '../src/lib/markdown.js';
import { decodeGraph, encodeGraph, linkTarget, shareUrl, withoutTarget } from '../src/lib/graph/share.js';
import { addNote, notes, notesInFrame, removeNote } from '../src/lib/graph/model.js';
import { readFileSync } from 'node:fs';

test('notes render Markdown, tables and math', () => {
  const h = renderNote('# Title\n\n**bold** and `code`\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n$f_A$ and $$x^2$$');
  assert.match(h, /<h1[^>]*>Title<\/h1>/);
  assert.match(h, /<strong>bold<\/strong>/);
  assert.match(h, /<code>code<\/code>/);
  assert.match(h, /<table>[\s\S]*<td>1<\/td>/);
  assert.match(h, /class="katex"/);
  assert.match(h, /class="katex-display"/);
});

test('notes show raw HTML as text and drop unsafe links', () => {
  const h = renderNote('<img src=x onerror=alert(1)> <script>alert(1)</script>\n\n<div onclick="x()">d</div>');
  assert.doesNotMatch(h, /<img|<script|<div/i);
  assert.match(h, /&lt;script&gt;/);
  for (const bad of ['javascript:alert(1)', 'JaVaScRiPt:alert(1)', 'data:text/html,<b>x</b>', 'vbscript:x', 'java\tscript:alert(1)']) {
    const l = renderNote(`[click](${bad})`);
    assert.doesNotMatch(l, /<a /, bad);
    assert.match(l, /click/);
  }
  assert.doesNotMatch(renderNote('![p](javascript:alert(1))'), /<img/);
  // KaTeX's \href is disabled (trust off).
  assert.doesNotMatch(renderNote('$\\href{javascript:alert(1)}{x}$'), /href="javascript/);
  // Attributes are escaped.
  assert.doesNotMatch(renderNote('[a](https://x.org/"onmouseover="alert(1) "t")'), /"onmouseover=/);
});

test('safe links: external in a new tab, in-app links in place', () => {
  assert.equal(safeUrl('https://ieee802.org/x'), 'https://ieee802.org/x');
  assert.equal(safeUrl('?example=v21-marvell'), '?example=v21-marvell');
  assert.equal(safeUrl('mailto:a@b.c'), 'mailto:a@b.c');
  assert.equal(safeUrl('javascript:x'), null);
  const ext = renderNote('[doc](https://example.com/a)');
  assert.match(ext, /<a href="https:\/\/example.com\/a" target="_blank" rel="noopener noreferrer">doc<\/a>/);
  const app = renderNote('[ex](?example=100g-sr-lane)');
  assert.match(app, /<a href="\?example=100g-sr-lane">ex<\/a>/);
});

test('notes model: add, remove, membership in a frame', () => {
  const g = { nodes: [], wires: [] };
  const a = addNote(g, [0, 0, 100, 50], 'a');
  const b = addNote(g, [500, 0, 100, 50], 'b');
  assert.deepEqual([a, b], ['note1', 'note2']);
  assert.deepEqual(notesInFrame(g, { x: -10, y: -10, w: 200, h: 100 }), ['note1']);
  removeNote(g, a);
  assert.deepEqual(notes(g).map((n) => n.id), ['note2']);
  assert.equal(addNote(g, [0, 0, 1, 1]), 'note1');
});

test('share links: a graph round-trips through #g=, examples through ?example=', async () => {
  const g = JSON.parse(readFileSync(new URL('../../examples/graphs/validation/v21-marvell.json', import.meta.url), 'utf8'));
  const data = await encodeGraph(g);
  assert.match(data, /^[A-Za-z0-9_-]+$/);
  assert.ok(data.length < 0.75 * JSON.stringify(g).length, `compressed ${data.length} chars`);
  assert.deepEqual(await decodeGraph(data), g);
  const url = shareUrl('https://lightstone-photonics.github.io/lightstone/?x=1#old', { data });
  assert.ok(url.startsWith('https://lightstone-photonics.github.io/lightstone/?x=1#g='));
  const u = new URL(url);
  assert.deepEqual(linkTarget(u.search, u.hash), { data });
  assert.equal(shareUrl('https://a.b/lightstone/', { example: 'v21-marvell' }), 'https://a.b/lightstone/?example=v21-marvell');
  assert.deepEqual(linkTarget('?example=v21-marvell', ''), { example: 'v21-marvell' });
  assert.equal(linkTarget('?x=1', '#y=2'), null);
  assert.equal(withoutTarget('https://a.b/l/?example=e&x=1#g=abc'), 'https://a.b/l/?x=1');
});

test('share links: damaged or foreign data gives a readable error', async () => {
  await assert.rejects(decodeGraph('!!!'), /damaged/);
  await assert.rejects(decodeGraph('AAAA'), /damaged|incomplete/);
  const notGraph = await encodeGraph({ hello: 1 });
  await assert.rejects(decodeGraph(notGraph), /not hold a Lightstone graph/);
});
