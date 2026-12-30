// Run with: npm run test:login-errors
// Built-UI tests: only a rejected password may be reported as a wrong password. All requests are
// intercepted, there is no backend and no network access.
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { after, before, test } from 'node:test';
import { chromium } from '@playwright/test';

let browser;
before(async () => {
    browser = await chromium.launch({
        executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH,
    });
});
after(async () => browser?.close());

const page502 = '<!DOCTYPE html><html><body><h1>Bad gateway</h1></body></html>';
const later = () => Math.floor(Date.now() / 1000) + 600;
const tooMany = () => ({
    status: 429,
    contentType: 'text/html',
    headers: { 'x-retry-not-before': String(later()) },
    body: page502,
});
const badGateway = () => ({ status: 502, contentType: 'text/html', body: page502 });

const SERVER = /Serwer ma teraz kłopot/;
const TOO_MANY = /Za dużo prób\. Spróbuj ponownie po godzinie \d\d:\d\d\./;
const WRONG = /się nie zgadza|Nieprawidłowe hasło/;

const templates = {
    tpl_auth_providers: '[]',
    tpl_atproto_id: '',
    tpl_client_name: 'SantuOS ID',
    tpl_client_url: '',
    tpl_client_favicon_updated: '',
    tpl_csrf_token: 'csrf',
    tpl_login_action: 'None',
    tpl_is_reg_open: 'true',
    tpl_passkey_reg_type: 'default resident_key',
    tpl_otp_length: '8',
    tpl_is_otp_enabled: 'true',
    tpl_device_user_code_length: '8',
    tpl_user_values_config: JSON.stringify({
        given_name: 'optional',
        family_name: 'optional',
        birthdate: 'optional',
        street: 'optional',
        zip: 'optional',
        city: 'optional',
        country: 'optional',
        phone: 'optional',
        tz: 'optional',
        preferred_username: { preferred_username: 'optional' },
    }),
};

// `api(method, path)` returns what to answer with, or nothing for the default
async function open(t, template, url, api) {
    const html = await readFile(
        new URL(`../../templates/html/${template}.html`, import.meta.url),
        'utf8',
    );
    const context = await browser.newContext({
        serviceWorkers: 'block',
        viewport: { width: 1366, height: 768 },
    });
    t.after(() => context.close());
    // a missing message should not take the 30 seconds of the default
    context.setDefaultTimeout(8000);
    await context.addCookies([{ name: 'locale', value: 'pl', url: 'http://localhost' }]);
    await context.addInitScript(() => {
        // the mocks have no real challenges, neither for the PoW nor for a passkey
        window.Worker = class {
            postMessage() {
                setTimeout(() => this.onmessage({ data: 'pow' }), 10);
            }
            terminate() {}
        };
        const bytes = () => new Uint8Array([1, 2, 3]).buffer;
        navigator.credentials.get = async () => ({
            id: 'key',
            type: 'public-key',
            rawId: bytes(),
            response: { authenticatorData: bytes(), clientDataJSON: bytes(), signature: bytes() },
            getClientExtensionResults: () => ({}),
        });
    });
    await context.route('**/*', async route => {
        const request = route.request();
        const { origin, pathname } = new URL(request.url());
        if (origin !== 'http://localhost') return route.abort();
        const path = pathname.replace(/^\/auth\/v1/, '');
        if (request.resourceType() === 'document') {
            return route.fulfill({
                contentType: 'text/html',
                body: html
                    .replace('{{lang}}', 'pl')
                    .replace(/\{%- for tpl in templates -%\}[\s\S]*?\{%- endfor %\}/, () =>
                        Object.entries(templates)
                            .map(([id, v]) => `<template id="${id}">${v}</template>`)
                            .join(''),
                    ),
            });
        }
        if (path.startsWith('/_app/') || path.startsWith('/assets/')) {
            const file = new URL(`../../static/v1${path}`, import.meta.url);
            return route.fulfill({ path: fileURLToPath(file) });
        }
        const answer = api(request.method(), path, request);
        if (answer) return route.fulfill(answer);
        if (path === '/pow') return route.fulfill({ contentType: 'text/plain', body: '1:x' });
        return route.fulfill({ status: 404, json: { error: 'NotFound', message: 'x' } });
    });
    const page = await context.newPage();
    await page.goto(`http://localhost/auth/v1${url}`);
    return page;
}

const openLogin = (t, authorize) =>
    open(t, 'oidc/authorize', '/oidc/authorize?client_id=rauthy&redirect_uri=x', (method, path) =>
        path === '/oidc/authorize' ? authorize() : undefined,
    );
const signIn = page => page.getByRole('button', { name: 'Zaloguj się', exact: true }).click();
const alert = page => page.locator('[role=alert]').filter({ hasText: /\S/ }).first();
const password = page => page.locator('input[name=password]');

for (const [name, answer, expected] of [
    ['502 with a page', badGateway, SERVER],
    ['empty 500', () => ({ status: 500, body: '' }), SERVER],
    [
        '404 with a page',
        () => ({ ...badGateway(), status: 404 }),
        /Coś poszło nie tak \(HTTP 404\)/,
    ],
    [
        'cut off 200',
        () => ({ status: 200, contentType: 'application/json', body: '{"code": "' }),
        /Coś poszło nie tak\./,
    ],
]) {
    test(`login: ${name} is not about the password`, async t => {
        const page = await openLogin(t, answer);
        await page.locator('input[name=email]').fill('rodzic@example.com');
        // twice, as the second try is where "wrong password" would show up
        for (let i = 0; i < 2; i++) {
            await signIn(page);
            await alert(page).filter({ hasText: expected }).waitFor();
            assert.equal(await password(page).count(), 0);
            assert.equal(
                await page.locator('input[name=email]').inputValue(),
                'rodzic@example.com',
            );
        }
        assert.doesNotMatch(await page.locator('body').innerText(), WRONG);
    });
}

test('login: a 401 still asks for the password, then calls it wrong', async t => {
    let answer = () => ({ status: 401, json: { error: 'Unauthorized', message: 'x' } });
    const page = await openLogin(t, () => answer());
    await page.locator('input[name=email]').fill('rodzic@example.com');
    await signIn(page);
    await password(page).fill('moje-dobre-haslo');
    await signIn(page);
    await alert(page).filter({ hasText: WRONG }).waitFor();

    // a server problem afterwards keeps what has been typed
    answer = badGateway;
    await signIn(page);
    await alert(page).filter({ hasText: SERVER }).waitFor();
    assert.equal(await password(page).inputValue(), 'moje-dobre-haslo');
});

const account = (t, user, api) => {
    const json = body => ({ json: body });
    return open(t, 'account', '/account', (method, path, request) => {
        const own = api(method, path, request);
        if (own) return own;
        if (path === '/oidc/sessioninfo') {
            const exp = later();
            return json({ user_id: 'u1', roles: 'user', state: 'Auth', csrf_token: 'c', exp });
        }
        if (path === '/users/u1') {
            return json({
                id: 'u1',
                email: 'rodzic@example.com',
                given_name: 'Ola',
                language: 'pl',
                roles: ['user'],
                groups: [],
                enabled: true,
                email_verified: true,
                created_at: 1,
                user_values: {},
                account_type: 'password',
                ...user,
            });
        }
        if (path === '/users/u1/webauthn') return json([]);
        if (path === '/i18n_config') return json({ common: ['pl', 'en'], admin: ['en'] });
        if (path === '/users/picture_config') {
            return json({ upload_allowed: true, content_len_limit: 1e7 });
        }
    });
};
const addKey = page => page.getByRole('button', { name: 'Zarejestruj nowy klucz dostępu' }).click();
const confirm = page => page.getByRole('button', { name: 'Potwierdź', exact: true }).click();

for (const [name, answer, expected] of [
    ['429', tooMany, TOO_MANY],
    ['502', badGateway, SERVER],
    [
        'wrong password',
        () => ({ status: 400, json: { error: 'BadRequest', message: 'Invalid password' } }),
        /Nieprawidłowe hasło/,
    ],
]) {
    test(`account, confirmed with the password: ${name}`, async t => {
        const page = await account(t, {}, (method, path) =>
            path === '/users/u1/mfa_token' ? answer() : undefined,
        );
        await addKey(page);
        await page.locator('dialog input[type=password]').fill('moje-dobre-haslo');
        await confirm(page);
        await page.locator('dialog').getByText(expected).waitFor();
        if (name !== 'wrong password') {
            assert.doesNotMatch(await page.locator('body').innerText(), WRONG);
        }
    });
}

test('account, confirmed with the passkey: a 429 is shown on the page', async t => {
    const page = await account(t, { webauthn_user_id: 'w' }, (method, path) => {
        if (path === '/users/webauthn_start') {
            return { json: { code: 'c', exp: 60, rcr: { publicKey: { challenge: 'YWJj' } } } };
        }
        if (path === '/users/webauthn_finish') return { status: 202, json: { code: 'svc' } };
        if (path === '/users/u1/mfa_token') return tooMany();
    });
    await addKey(page);
    await confirm(page);
    await page.getByText(TOO_MANY).waitFor();
});

test('account, confirmed with the email code: a 429 is shown on the page', async t => {
    const page = await account(t, {}, (method, path) => {
        if (path === '/users/u1/otp') {
            return { json: [{ id: 1, otp_kind: 'email', kind: 'email', is_active: true }] };
        }
        if (path === '/users/otp_start') return { json: { code: 'c', exp: later() } };
        if (path === '/users/otp_finish') return { status: 202, json: { code: 'svc' } };
        if (path === '/users/u1/mfa_token') return tooMany();
    });
    await page.getByText('Włączone kody z maila').waitFor();
    await addKey(page);
    await confirm(page);
    await page.locator('input[name=otp]').fill('12345678');
    await page.getByText(TOO_MANY).waitFor();
});

test('account: a picture upload with a 429 can be tried again', async t => {
    const page = await account(t, {}, (method, path) =>
        method === 'PUT' && path === '/users/u1/picture' ? tooMany() : undefined,
    );
    const input = page.locator('input[type=file]').first();
    await input.setInputFiles({
        name: 'a.png',
        mimeType: 'image/png',
        buffer: Buffer.from('x'),
    });
    await page.getByText(TOO_MANY).waitFor();
    assert.equal(await input.isDisabled(), false);
});

test('device code: a 404 page of a proxy does not call the code wrong', async t => {
    const page = await open(t, 'device', '/device', (method, path) => {
        if (path === '/oidc/sessioninfo') return { json: { state: 'Auth' } };
        if (path === '/oidc/device/verify') return { ...badGateway(), status: 404 };
    });
    await page.locator('input[name=userCode]').fill('K7QM2XPD');
    await page.getByRole('button', { name: 'Dalej' }).click();
    await alert(page)
        .filter({ hasText: /Coś poszło nie tak/ })
        .waitFor();
    assert.doesNotMatch(await page.locator('body').innerText(), /nie pasuje/);
});
