// Links that open a graph in the editor (docs/architecture.md, Section 7.9):
//   ?example=<id>   a bundled example graph (examples/graphs/{links,validation}/<id>.json)
//   #g=<data>       any graph: its JSON, deflate-compressed (raw) and base64url-encoded. The
//                   fragment is not sent to the server, so the graph stays in the link.

const MAX_JSON = 4 * 1024 * 1024; // decompressed size limit [bytes] (guards against zip bombs)

function toBase64Url(bytes) {
  let s = '';
  for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(s).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}

function fromBase64Url(text) {
  const b = text.replace(/-/g, '+').replace(/_/g, '/');
  const s = atob(b + '='.repeat((4 - (b.length % 4)) % 4));
  return Uint8Array.from(s, (c) => c.charCodeAt(0));
}

async function readAll(stream, limit) {
  const parts = [];
  let n = 0;
  const reader = stream.getReader();
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    n += value.length;
    if (n > limit) {
      await reader.cancel();
      throw new Error('the graph in the link is too large');
    }
    parts.push(value);
  }
  const out = new Uint8Array(n);
  let o = 0;
  for (const p of parts) {
    out.set(p, o);
    o += p.length;
  }
  return out;
}

/** Graph document → `#g=` payload. */
export async function encodeGraph(g) {
  const bytes = new TextEncoder().encode(JSON.stringify(g));
  const z = new Blob([bytes]).stream().pipeThrough(new CompressionStream('deflate-raw'));
  return toBase64Url(await readAll(z, Infinity));
}

/** `#g=` payload → graph document (throws with a readable message if it is not one). */
export async function decodeGraph(data) {
  let bytes;
  try {
    bytes = fromBase64Url(data);
  } catch {
    throw new Error('the link is damaged (not base64url)');
  }
  let json;
  try {
    const z = new Blob([bytes]).stream().pipeThrough(new DecompressionStream('deflate-raw'));
    json = new TextDecoder().decode(await readAll(z, MAX_JSON));
  } catch (e) {
    throw new Error(String(e?.message ?? e).includes('too large') ? e.message : 'the link is damaged or incomplete');
  }
  const g = JSON.parse(json);
  if (!g || !Array.isArray(g.nodes) || !Array.isArray(g.wires ?? [])) throw new Error('the link does not hold a Lightstone graph');
  g.wires ??= [];
  g.settings ??= {};
  return g;
}

/** What a page address asks to open: { example } or { data }, or null. */
export function linkTarget(search, hash) {
  const h = new URLSearchParams(String(hash ?? '').replace(/^#/, ''));
  if (h.get('g')) return { data: h.get('g') };
  const ex = new URLSearchParams(search ?? '').get('example');
  return ex ? { example: ex } : null;
}

/** The page address without a link target (other query parameters are kept). */
export function withoutTarget(href) {
  const u = new URL(href);
  u.searchParams.delete('example');
  const h = new URLSearchParams(u.hash.replace(/^#/, ''));
  h.delete('g');
  u.hash = h.toString();
  return u.toString();
}

/** Link to the app at `href` that opens an example (`{ example }`) or a graph (`{ data }`). */
export function shareUrl(href, target) {
  const u = new URL(withoutTarget(href));
  u.hash = '';
  if (target.example) u.searchParams.set('example', target.example);
  else u.hash = `g=${target.data}`;
  return u.toString();
}
