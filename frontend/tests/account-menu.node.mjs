// The account menu must lead to pages which exist: /family never did and ended on the public start page.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';

const read = path => readFileSync(new URL(`../src/${path}`, import.meta.url), 'utf8');

test('the account page links to the family panel', () => {
    const frame = read('lib/SantuFrame.svelte');
    assert.match(frame, /href="https:\/\/id\.santuos\.com\/rodzina\?lang=/);
    assert.doesNotMatch(frame, /id\.santuos\.com\/family/);
});

test('the public start page does not offer the admin panel', () => {
    assert.doesNotMatch(read('routes/+page.svelte'), /auth\/v1\/admin/);
});
