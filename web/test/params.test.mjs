// Decimal input parser (lib/params.js): '.' always, ',' accepted, independent of the browser locale.
import test from 'node:test';
import assert from 'node:assert/strict';
import { parseNum } from '../src/lib/params.js';

test('parseNum accepts a point or a comma as decimal separator', () => {
  assert.equal(parseNum('105.25'), 105.25);
  assert.equal(parseNum('105,25'), 105.25);
  assert.equal(parseNum(' 26.5625 '), 26.5625);
  assert.equal(parseNum('-0.4'), -0.4);
  assert.equal(parseNum('.5'), 0.5);
  assert.equal(parseNum('1e-3'), 0.001);
  assert.equal(parseNum(53), 53);
});

test('parseNum rejects text that is not a single number', () => {
  for (const t of ['', '  ', 'abc', '1,2,3', '1.2.3', '10 GBd', null, undefined]) {
    assert.ok(Number.isNaN(parseNum(t)), `${JSON.stringify(t)} should be NaN`);
  }
});
