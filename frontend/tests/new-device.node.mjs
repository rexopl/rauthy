// Run with: node --test tests/new-device.node.mjs
// The note which the device page leaves for the device list. No backend or network access.
import assert from 'node:assert/strict';
import { after, before, beforeEach, test } from 'node:test';
import { createServer } from 'vite';

let server;
let notes;
let stored = new Map();
const storageDescriptor = Object.getOwnPropertyDescriptor(globalThis, 'sessionStorage');

function useStorage(value) {
    Object.defineProperty(globalThis, 'sessionStorage', { configurable: true, value });
}

before(async () => {
    server = await createServer({
        configFile: false,
        server: { middlewareMode: true, watch: null },
    });
    notes = await server.ssrLoadModule('/src/lib/devices/newDevice.ts');
});

after(async () => {
    await server.close();
    if (storageDescriptor) {
        Object.defineProperty(globalThis, 'sessionStorage', storageDescriptor);
    } else {
        delete globalThis.sessionStorage;
    }
});

beforeEach(() => {
    stored = new Map();
    useStorage({
        getItem: key => stored.get(key) ?? null,
        setItem: (key, value) => stored.set(key, value),
        removeItem: key => stored.delete(key),
    });
});

test('the list waits for a minute for the user who allowed the device', () => {
    notes.expectNewDevice('parent', ['old']);
    const note = notes.expectedNewDevice('parent');
    assert.deepEqual(note.known, ['old']);
    assert.ok(note.until > Date.now() && note.until <= Date.now() + notes.WAIT_MS);
    assert.equal(notes.expectedNewDevice('somebody else'), undefined);
    notes.forgetNewDevice();
    assert.equal(notes.expectedNewDevice('parent'), undefined);
});

test('nothing is expected without a note, after the minute or with a broken value', t => {
    assert.equal(notes.expectedNewDevice('parent'), undefined);
    notes.expectNewDevice('parent', []);
    const now = Date.now();
    t.mock.method(Date, 'now', () => now + notes.WAIT_MS + 1);
    assert.equal(notes.expectedNewDevice('parent'), undefined);
    stored.set([...stored.keys()][0], '{');
    assert.equal(notes.expectedNewDevice('parent'), undefined);
});

test('a browser without storage does not break the page', () => {
    const blocked = () => {
        throw new Error('blocked');
    };
    useStorage({ getItem: blocked, setItem: blocked, removeItem: blocked });
    notes.expectNewDevice('parent', []);
    assert.equal(notes.expectedNewDevice('parent'), undefined);
    notes.forgetNewDevice();
});
