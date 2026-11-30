// Small path helpers for nested parameter objects ("vcsel.wavelength").

export const get = (obj, path) => path.split('.').reduce((o, k) => (o == null ? undefined : o[k]), obj);
export function set(obj, path, value) {
  const ks = path.split('.');
  const last = ks.pop();
  const t = ks.reduce((o, k) => (o[k] ??= {}), obj);
  t[last] = value;
}

/**
 * Number typed by the user, always with '.' as decimal point; a ',' is accepted too (German or
 * French keyboards). NaN if it is not a number. Decimal inputs use type="text" with this
 * parser, because <input type="number"> shows the browser's locale ("105,25").
 */
export function parseNum(text) {
  const t = String(text ?? '').trim().replace(/\s/g, '').replace(',', '.');
  return t === '' || !/^[+-]?(\d+\.?\d*|\.\d+)(e[+-]?\d+)?$/i.test(t) ? NaN : Number(t);
}
