// Run with: npm run test:too-many
// Error answers which are not JSON, above all HTTP 429, no answer at all and the sentences for
// adding a passkey. No backend or network access.
import assert from 'node:assert/strict';
import { resolve } from 'node:path';
import { after, before, beforeEach, test } from 'node:test';
import { createServer } from 'vite';
import config from '../svelte.config.js';

process.env.TZ = 'Europe/Warsaw';

let server;
let api;
const storageDescriptor = Object.getOwnPropertyDescriptor(globalThis, 'localStorage');

before(async () => {
    Object.defineProperty(globalThis, 'localStorage', {
        configurable: true,
        value: { getItem: () => null },
    });
    server = await createServer({
        configFile: false,
        server: { middlewareMode: true, watch: null },
        resolve: {
            alias: Object.fromEntries(
                Object.entries(config.kit.alias).map(([key, path]) => [key, resolve(path)]),
            ),
        },
    });
    api = await server.ssrLoadModule('/src/api/fetch.ts');
});

after(async () => {
    await server?.close();
    delete globalThis.document;
    if (storageDescriptor) {
        Object.defineProperty(globalThis, 'localStorage', storageDescriptor);
    } else {
        delete globalThis.localStorage;
    }
});

const setLang = lang => (globalThis.document = { documentElement: { lang }, cookie: '' });
beforeEach(() => setLang('pl'));

const messages = () => server.ssrLoadModule('/src/lib/santuErrors.ts');
const html = '<!DOCTYPE html><html><body><h1>Za dużo prób</h1></body></html>';
const nbf = date => String(Math.floor(new Date(date).getTime() / 1000));
const headers = value => new Headers(value === undefined ? {} : { 'x-retry-not-before': value });

function answer(t, status, body, extra = {}) {
    t.mock.method(globalThis, 'fetch', async () => new Response(body, { status, headers: extra }));
}

test('429 with an HTML page ends with a sentence, not with an exception', async t => {
    answer(t, 429, html, { 'content-type': 'text/html', 'x-retry-not-before': '4102444800' });
    for (const [lang, start] of [
        ['pl', 'Za dużo prób. Spróbuj ponownie'],
        ['en', 'Too many attempts. Try again'],
    ]) {
        setLang(lang);
        const res = await api.fetchPost('/auth/v1/oidc/authorize', {});
        assert.equal(res.status, 429);
        assert.equal(res.headers.get('x-retry-not-before'), '4102444800');
        assert.equal(res.body, undefined);
        assert.equal(res.error.error, 'TooManyRequests');
        assert.ok(res.error.message.startsWith(start), res.error.message);
        assert.doesNotMatch(res.error.message, /</);
    }
});

test('empty, cut off and foreign error bodies do not throw', async t => {
    for (const [status, body] of [
        [429, ''],
        [502, html],
        [403, html],
        [500, '{"message": "cut'],
        [500, 'null'],
    ]) {
        answer(t, status, body);
        const res = await api.fetchGet('/auth/v1/tos/latest');
        assert.equal(res.status, status);
        assert.ok(res.error.message.length > 0);
        assert.doesNotMatch(res.error.message, /<|cut/);
        const direct = await api.errorFromResponse(new Response(body, { status }));
        assert.ok(direct.message.length > 0);
    }
});

test('a cut off successful answer is reported as an error', async t => {
    answer(t, 200, '{"scopes": "open', { 'content-type': 'application/json' });
    const res = await api.fetchGet('/auth/v1/oidc/sessioninfo');
    assert.equal(res.body, undefined);
    assert.ok(res.error.message);
});

test('JSON answers are passed on as before', async t => {
    const error = { timestamp: 1, error: 'BadRequest', message: 'from the server' };
    answer(t, 400, JSON.stringify(error));
    assert.deepEqual((await api.fetchPost('/x', {})).error, error);
    answer(t, 200, '{"a":1}', { 'content-type': 'application/json' });
    const res = await api.fetchGet('/x');
    assert.deepEqual(res.body, { a: 1 });
    assert.equal(res.error, undefined);
});

test('passkey and email code report a 429 instead of hanging', async t => {
    t.mock.method(console, 'error', () => {});
    answer(t, 429, html);
    const { webauthnAuth } = await server.ssrLoadModule('/src/mfa/webauthn/authentication.ts');
    const { webauthnReg } = await server.ssrLoadModule('/src/mfa/webauthn/registration.ts');
    const otp = await server.ssrLoadModule('/src/mfa/otp/authentication.ts');
    const expected = 'Za dużo prób. Spróbuj ponownie później.';
    assert.equal((await webauthnAuth('Test', 'invalid', 'timeout')).error, expected);
    assert.equal((await webauthnReg('u', 'key', 'i', 't', undefined, 'csrf')).error, expected);
    assert.equal((await otp.otpAuthStart('1', 'Test')).error, expected);
    assert.equal((await otp.otpAuthResend('c')).error, expected);
    assert.equal((await otp.otpAuthFinish('c', '123456')).error, expected);
});

test('adding a passkey reports any answer which is not JSON', async t => {
    const { webauthnReg } = await server.ssrLoadModule('/src/mfa/webauthn/registration.ts');
    for (const [status, body] of [
        [502, html],
        [403, html],
        [500, ''],
    ]) {
        answer(t, status, body);
        const res = await webauthnReg('u', 'key', 'i', 't', undefined, 'csrf');
        assert.equal(res.error, `Coś poszło nie tak (HTTP ${status}). Spróbuj ponownie.`);
    }
    answer(t, 400, '{"error": "BadRequest", "message": "from the server"}');
    const res = await webauthnReg('u', 'key', 'i', 't', undefined, 'csrf');
    assert.equal(res.error, 'from the server');
});

test('without a network every request ends with a sentence, not with an exception', async t => {
    t.mock.method(console, 'error', () => {});
    t.mock.method(globalThis, 'fetch', async () => {
        throw new TypeError('fetch failed');
    });
    for (const [lang, expected] of [
        ['pl', 'Brak połączenia. Sprawdź internet i spróbuj ponownie.'],
        ['en', 'No connection. Check your internet and try again.'],
    ]) {
        setLang(lang);
        for (const res of [
            await api.fetchGet('/x'),
            await api.fetchPost('/x', {}),
            await api.fetchPut('/x'),
            await api.fetchDelete('/x'),
        ]) {
            // neither a success nor anything a caller takes for an answer of the server
            assert.equal(res.status, 0);
            assert.equal(res.body, undefined);
            assert.equal(res.text, undefined);
            assert.equal(res.error.error, 'Offline');
            assert.equal(res.error.message, expected);
        }
    }
    setLang('pl');
    const expected = 'Brak połączenia. Sprawdź internet i spróbuj ponownie.';
    const { webauthnAuth } = await server.ssrLoadModule('/src/mfa/webauthn/authentication.ts');
    const { webauthnReg } = await server.ssrLoadModule('/src/mfa/webauthn/registration.ts');
    const otp = await server.ssrLoadModule('/src/mfa/otp/authentication.ts');
    assert.equal((await webauthnAuth('Test', 'invalid', 'timeout')).error, expected);
    assert.equal((await webauthnReg('u', 'key', 'i', 't', undefined, 'csrf')).error, expected);
    assert.equal((await otp.otpAuthStart('1', 'Test')).error, expected);
    assert.equal((await otp.otpAuthFinish('c', '123456')).error, expected);
});

// `start` and `finish` are `[status, body]` of the two requests for a new passkey
async function addPasskey(t, start, finish) {
    const answers = [start, finish];
    t.mock.method(globalThis, 'fetch', async () => {
        const [status, body] = answers.shift();
        return new Response(JSON.stringify(body), { status });
    });
    const bytes = new ArrayBuffer(1);
    const create = async () => ({
        id: 'key',
        type: 'public-key',
        rawId: bytes,
        response: { attestationObject: bytes, clientDataJSON: bytes },
        getClientExtensionResults: () => ({}),
    });
    // Node 20 has no `navigator` at all, newer ones only a getter
    const descriptor = Object.getOwnPropertyDescriptor(globalThis, 'navigator');
    Object.defineProperty(globalThis, 'navigator', {
        configurable: true,
        value: { credentials: { create } },
    });
    t.after(() => {
        if (descriptor) {
            Object.defineProperty(globalThis, 'navigator', descriptor);
        } else {
            delete globalThis.navigator;
        }
    });
    const { webauthnReg } = await server.ssrLoadModule('/src/mfa/webauthn/registration.ts');
    return (await webauthnReg('u', 'key', 'i', 't', undefined, 'csrf')).error;
}

const options = { publicKey: { challenge: 'YWJj', user: { id: 'YWJj' } } };
const fromServer = { error: 'BadRequest', message: 'from the server' };

test('adding a passkey shows what the server says, or our own sentence', async t => {
    for (const [lang, ours] of [
        ['pl', 'Nie udało się dodać klucza dostępu. Spróbuj ponownie.'],
        ['en', 'The passkey could not be added. Try again.'],
    ]) {
        setLang(lang);
        assert.equal(await addPasskey(t, [400, { error: 'BadRequest' }]), ours);
        for (const status of [400, 406]) {
            const finish = [status, fromServer];
            assert.equal(await addPasskey(t, [200, options], finish), 'from the server');
            assert.equal(await addPasskey(t, [200, options], [status, {}]), ours);
        }
    }
    assert.equal(await addPasskey(t, [200, options], [201, {}]), undefined);
});

test('the sentence names the local time, rounded up to the minute', async () => {
    const { tooManyMessage } = await messages();
    const now = new Date('2026-12-30T14:00:00+01:00');
    const today = headers(nbf('2026-12-30T14:04:01+01:00'));
    const tomorrow = headers(nbf('2026-12-30T23:59:30+01:00'));
    const nextYear = headers(nbf('2027-01-01T08:00:00+01:00'));

    assert.equal(tooManyMessage(today, now), 'Za dużo prób. Spróbuj ponownie po godzinie 14:05.');
    assert.equal(
        tooManyMessage(tomorrow, now),
        'Za dużo prób. Spróbuj ponownie 31 grudnia po godzinie 00:00.',
    );
    assert.match(tooManyMessage(nextYear, now), / 1 stycznia 2027 po godzinie 08:00\.$/);
    setLang('en');
    assert.equal(tooManyMessage(today, now), 'Too many attempts. Try again after 14:05.');
    assert.equal(
        tooManyMessage(tomorrow, now),
        'Too many attempts. Try again on 31 December after 00:00.',
    );
});

test('without a usable header there is no time and no timer', async () => {
    const { tooManyMessage, retryDelay, isTooManyMessage } = await messages();
    for (const value of [undefined, '', 'soon', '-5', '0', '1.5', '1e9', '9'.repeat(30)]) {
        assert.equal(tooManyMessage(headers(value)), 'Za dużo prób. Spróbuj ponownie później.');
        assert.equal(retryDelay(headers(value)), undefined, String(value));
    }
    assert.ok(isTooManyMessage(tooManyMessage(headers())));
    assert.ok(!isTooManyMessage('Invalid user credentials'));
    assert.ok(!isTooManyMessage(undefined));
});

test('the delay is always fine for setTimeout', async () => {
    const { retryDelay } = await messages();
    const now = 1_000_000_000_000;
    assert.equal(retryDelay(headers('1000000060'), now), 60_000);
    assert.equal(retryDelay(headers('1000000000'), now), undefined);
    assert.equal(retryDelay(headers('999999000'), now), undefined);
    assert.equal(retryDelay(headers('4000000000'), now), 2 ** 31 - 1);
});
