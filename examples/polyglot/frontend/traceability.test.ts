import assert from 'node:assert/strict';
import test from 'node:test';
import { typescriptFeature } from './feature.ts';

test('typescriptRequirementTest', () => {
  assert.equal(typescriptFeature(), 'ok');
});
