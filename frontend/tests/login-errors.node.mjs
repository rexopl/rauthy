// Run with: npm run test:login-errors
// Built-UI tests: only a rejected password may be reported as a wrong password, and the pages say
// what happened without a network and around the email code. All requests are intercepted, there is
// no backend and no network access.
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
async function open(t, template, url, api, { tpl = {}, lang = 'pl', ...options } = {}) {
    const html = await readFile(
        new URL(`../../templates/html/${template}.html`, import.meta.url),
        'utf8',
    );
    const context = await browser.newContext({
        serviceWorkers: 'block',
        viewport: { width: 1366, height: 768 },
        ...options,
    });
    t.after(() => context.close());
    // a missing message should not take the 30 seconds of the default
    context.setDefaultTimeout(8000);
    await context.addCookies([{ name: 'locale', value: lang, url: 'http://localhost' }]);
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
                    .replace('{{lang}}', lang)
                    .replace(/\{%- for tpl in templates -%\}[\s\S]*?\{%- endfor %\}/, () =>
                        Object.entries({ ...templates, ...tpl })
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
        if (answer === 'offline') return route.abort('internetdisconnected');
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

const account = (t, user, api) => openAccount(t, 'account', '/account', user, api);
// the other pages of somebody who is logged in need the same answers
const openAccount = (t, template, url, user, api) => {
    const json = body => ({ json: body });
    return open(t, template, url, (method, path, request) => {
        const own = api(method, path, request);
        if (own) return own;
        if (path === '/oidc/sessioninfo') {
            const exp = later();
            const roles = 'user,rauthy_admin';
            return json({ user_id: 'u1', roles, state: 'Auth', csrf_token: 'c', exp });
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

const OFFLINE = /Brak połączenia\. Sprawdź internet i spróbuj ponownie\./;
const email = page => page.locator('input[name=email]');
const json = (body, status = 200) => ({ status, contentType: 'application/json', json: body });

test('offline: login says so instead of spinning', async t => {
    const page = await openLogin(t, () => 'offline');
    await email(page).fill('rodzic@example.com');
    await signIn(page);
    await alert(page).filter({ hasText: OFFLINE }).waitFor();
    await page.locator('button[type=submit]:enabled', { hasText: 'Zaloguj się' }).waitFor();
    assert.equal(await email(page).inputValue(), 'rodzic@example.com');
    assert.equal(await password(page).count(), 0);
});

test('offline: the terms stay open instead of being cancelled without a word', async t => {
    const tos = json({ ts: 1, author: 'a', is_html: false, content: 'Regulamin.' });
    const page = await open(
        t,
        'oidc/authorize',
        '/oidc/authorize?client_id=rauthy&redirect_uri=x',
        (method, path) => {
            if (path === '/oidc/authorize' && method === 'POST') {
                return json({ tos_await_code: 'c' }, 206);
            }
            if (path === '/tos/latest') return tos;
            if (path === '/tos/accept') return 'offline';
        },
    );
    await email(page).fill('rodzic@example.com');
    await signIn(page);
    const accept = page.locator('dialog button', { hasText: 'Zaakceptuj' });
    await accept.click();
    await page.locator('dialog [role=alert]', { hasText: OFFLINE }).waitFor();
    assert.ok(await accept.isVisible());
});

test('offline: the device page does not send away to the login', async t => {
    const page = await open(t, 'device', '/device?code=abc', (method, path) =>
        path === '/oidc/sessioninfo' ? 'offline' : undefined,
    );
    await alert(page).filter({ hasText: OFFLINE }).waitFor();
    assert.equal(new URL(page.url()).pathname, '/auth/v1/device');
});

test('offline: logout says so and can be tried again with the same token', async t => {
    const tokens = [];
    let online = false;
    const page = await open(t, 'oidc/logout', '/oidc/logout', (method, path, request) => {
        if (path === '/oidc/logout' && method === 'POST') {
            tokens.push(request.headers()['x-csrf-token']);
            return online ? { status: 200, body: '' } : 'offline';
        }
        if (path === '/') return { status: 200, body: 'start' };
    });
    const logout = page.locator('#santu-page button').first();
    await logout.click();
    await alert(page).filter({ hasText: OFFLINE }).waitFor();
    online = true;
    await logout.click();
    await page.waitForURL('**/auth/v1/');
    assert.deepEqual(tokens, ['csrf', 'csrf']);
});

// `answer` is what the server says to the logout, which starts by itself with an `id_token_hint`
async function logoutToApp(t, answer) {
    const target = 'https://app.example/bye';
    const url = `/oidc/logout?id_token_hint=x&post_logout_redirect_uri=${target}&state=s`;
    const seen = { posted: 0, opened: [] };
    const page = await open(t, 'oidc/logout', url, (method, path) => {
        if (path === '/oidc/logout' && method === 'POST') {
            seen.posted++;
            return answer(`${target}?state=s`);
        }
    });
    page.on('framenavigated', frame => seen.opened.push(frame.url()));
    return { page, seen };
}

test('logout to another app: ends on "signed out", never opens the address itself', async t => {
    const { page, seen } = await logoutToApp(t, location => ({
        status: 302,
        headers: { location },
    }));
    await page.getByRole('heading', { name: 'Wylogowano' }).waitFor();
    await page.waitForTimeout(500);
    assert.equal(seen.posted, 1);
    assert.equal(new URL(page.url()).pathname, '/auth/v1/oidc/logout');

    await page.getByRole('button', { name: 'Przejdź do strony głównej' }).click();
    await page.waitForURL('http://localhost/auth/v1/');
    assert.deepEqual(
        seen.opened.filter(url => !url.startsWith('http://localhost/')),
        [],
    );
});

for (const [name, answer, expected] of [
    ['no network', () => 'offline', OFFLINE],
    ['502', badGateway, SERVER],
    ['500', () => json({ error: 'Database', message: 'x' }, 500), SERVER],
]) {
    test(`logout to another app: ${name} is not reported as signed out`, async t => {
        const { page, seen } = await logoutToApp(t, answer);
        await alert(page).filter({ hasText: expected }).waitFor();
        await page.locator('#santu-page button:enabled', { hasText: 'Wyloguj się' }).click();
        await alert(page).filter({ hasText: expected }).waitFor();
        assert.equal(seen.posted, 2);
        assert.doesNotMatch(await page.locator('body').innerText(), /Wylogowano/);
    });
}

test('logout: a refused request is told and does not look like signed out', async t => {
    const page = await open(t, 'oidc/logout', '/oidc/logout', (method, path) =>
        path === '/oidc/logout' && method === 'POST'
            ? json({ error: 'BadRequest', message: 'x' }, 400)
            : undefined,
    );
    await page.locator('#santu-page button').first().click();
    await alert(page)
        .filter({ hasText: /Strona czekała zbyt długo/ })
        .waitFor();
    assert.equal(new URL(page.url()).pathname, '/auth/v1/oidc/logout');
    // the token is still there
    assert.notEqual(await page.evaluate(() => localStorage.length), 0);

    await page.getByRole('button', { name: 'Anuluj' }).click();
    await page.waitForURL('http://localhost/auth/v1/');
});

test('terms: declining ends with the deadline, the clock ends with the dialog', async t => {
    const page = await open(
        t,
        'oidc/authorize',
        '/oidc/authorize?client_id=rauthy&redirect_uri=x',
        (method, path) => {
            if (path === '/oidc/authorize' && method === 'POST') {
                return json({ tos_await_code: 'c' }, 206);
            }
            if (path === '/tos/latest') {
                const opt_until = Math.floor(Date.now() / 1000) + 1;
                return json({ ts: 1, author: 'a', is_html: false, content: 'x', opt_until });
            }
        },
    );
    await page.evaluate(() => {
        window.running = new Set();
        const { setInterval, clearInterval } = window;
        window.setInterval = (...args) => {
            const id = setInterval(...args);
            window.running.add(id);
            return id;
        };
        window.clearInterval = id => {
            window.running.delete(id);
            clearInterval(id);
        };
    });
    await email(page).fill('rodzic@example.com');
    await signIn(page);
    const buttons = page.locator('dialog[open] button');
    await buttons.filter({ hasText: 'Odrzuć' }).waitFor();
    assert.equal(await page.evaluate(() => window.running.size), 1);
    // a few seconds of tolerance after the deadline
    await buttons.filter({ hasText: 'Odrzuć' }).waitFor({ state: 'detached' });
    await buttons.filter({ hasText: 'Anuluj' }).click();
    await page.waitForFunction(() => window.running.size === 0);
});

const SESSION_GONE = ['No valid session', 'Unauthorized Session'];

test('the server still sends the messages for a session which is gone', async () => {
    const rs = await readFile(
        new URL('../../src/data/src/entity/principal.rs', import.meta.url),
        'utf8',
    );
    // the check which `post_authorize_handle` does first, not the same words anywhere in the file
    const [, check] = rs.split('pub fn validate_session_auth_or_init');
    const [body] = check.split('#[inline');
    for (const message of SESSION_GONE) {
        assert.ok(body.includes(`"${message}"`), message);
    }
});

for (const message of SESSION_GONE) {
    test(`login: a 401 "${message}" is about the page, not the password`, async t => {
        let answer = message;
        const page = await openLogin(t, () =>
            json({ error: 'Unauthorized', message: answer }, 401),
        );
        const gone = /Strona czekała zbyt długo\. Odśwież ją/;
        await email(page).fill('rodzic@example.com');
        await signIn(page);
        await alert(page).filter({ hasText: gone }).waitFor();
        assert.equal(await password(page).count(), 0);

        // the same after the password has been asked for
        answer = 'Invalid user credentials';
        await signIn(page);
        await password(page).fill('moje-dobre-haslo');
        answer = message;
        await signIn(page);
        await alert(page).filter({ hasText: gone }).waitFor();
        assert.doesNotMatch(await page.locator('body').innerText(), WRONG);
    });
}

// signs in up to the dialog for the email code, which is valid for `secs` seconds
async function openOtp(t, secs, extra = () => undefined) {
    const page = await open(
        t,
        'oidc/authorize',
        '/oidc/authorize?client_id=rauthy&redirect_uri=x',
        (method, path) => {
            const answer = extra(path);
            if (answer) return answer;
            if (path === '/oidc/authorize' && method === 'POST') {
                return json({ code: 'c', active_otps: [{ otp_id: '1', otp_kind: 'Email' }] });
            }
            if (path === '/users/otp_start') {
                return json({ code: 'x', exp: Math.floor(Date.now() / 1000) + secs });
            }
        },
    );
    await email(page).fill('rodzic@example.com');
    await signIn(page);
    await page.locator('dialog input[name=otp]').waitFor();
    return page;
}

test('email code: the countdown ends with the dialog and keeps the message', async t => {
    const page = await openOtp(t, 7, path =>
        path === '/users/otp_finish'
            ? json({ error: 'BadRequest', message: 'Zly kod z testu' }, 400)
            : undefined,
    );
    await page.locator('dialog input[name=otp]').fill('12345678');
    await alert(page).filter({ hasText: 'Zly kod z testu' }).waitFor();
    // well after the code would have expired
    await page.waitForTimeout(6000);
    const text = await page.locator('body').innerText();
    assert.match(text, /Zly kod z testu/);
    assert.doesNotMatch(text, /Kod wygasł/);
});

test('email code: "send again" with an empty field does not complain about it', async t => {
    let resent = 0;
    const page = await openOtp(t, 600, path => {
        if (path === '/users/otp_resend') {
            resent++;
            return resent === 1 ? { status: 200, body: '' } : 'offline';
        }
    });
    const dialog = page.locator('dialog', { has: page.locator('input[name=otp]') });
    // the field takes the focus by itself, only then clicking away blurs it
    await page.waitForFunction(() => document.activeElement?.getAttribute('name') === 'otp');
    const resend = dialog.getByRole('button', { name: 'Wyślij kod ponownie' });
    await resend.click();
    await page.waitForTimeout(500);
    assert.equal(resent, 1);
    assert.doesNotMatch(await dialog.innerText(), /Nieprawidłowy wpis/);

    // a failed resend is told in the dialog
    await dialog.locator('button[type=button]:enabled', { hasText: 'Wyślij kod' }).click();
    await dialog.locator('[role=alert]', { hasText: OFFLINE }).waitFor();

    // "Ok" still checks the field
    await dialog.getByRole('button', { name: 'Ok' }).click();
    await dialog.getByText('Nieprawidłowy wpis').waitFor();
});

test('email code: without a network the dialog stays for another try', async t => {
    let tries = 0;
    let online = false;
    const page = await openOtp(t, 600, path => {
        if (path !== '/users/otp_finish') return;
        tries++;
        return online ? json({ loc: '#zalogowano' }, 202) : 'offline';
    });
    const dialog = page.locator('dialog', { has: page.locator('input[name=otp]') });
    await dialog.locator('input[name=otp]').fill('12345678');
    await dialog.locator('[role=alert]', { hasText: OFFLINE }).waitFor();
    const left = async () => Number((await dialog.innerText()).match(/(\d+)\s+s\b/)[1]);
    const before = await left();
    // longer than an error which ends the login is shown
    await page.waitForTimeout(4000);
    assert.ok(await dialog.isVisible());
    // the countdown goes on, and nothing has been sent again by itself
    assert.ok((await left()) < before);
    assert.equal(tries, 1);

    online = true;
    await dialog.getByRole('button', { name: 'Ok' }).click();
    await page.waitForURL('**#zalogowano');
    await page.waitForTimeout(3500);
    assert.equal(tries, 2);
    assert.doesNotMatch(await page.locator('body').innerText(), OFFLINE);
});

test('account: without a network it says so instead of sending to the login', async t => {
    const page = await account(t, {}, (method, path) =>
        path === '/users/u1' ? 'offline' : undefined,
    );
    await alert(page).filter({ hasText: OFFLINE }).waitFor();
    await page.getByRole('button', { name: 'Spróbuj ponownie' }).waitFor();
    await page.waitForTimeout(1000);
    assert.equal(new URL(page.url()).pathname, '/auth/v1/account');
});

// not `waitForURL`: for a 401, `fetch.ts` reloads the page as well, which aborts one of the two
// navigations
async function sentToLogin(page) {
    for (let i = 0; i < 80 && !page.url().includes('/oidc/authorize?'); i++) {
        await page.waitForTimeout(100);
    }
    assert.match(page.url(), /\/oidc\/authorize\?/);
}

for (const status of [401, 404]) {
    test(`account: a ${status} for the user still sends to the login`, async t => {
        const page = await account(t, {}, (method, path) =>
            path === '/users/u1' ? json({ error: 'x', message: 'x' }, status) : undefined,
        );
        await sentToLogin(page);
    });
}

const retry = page => page.getByRole('button', { name: /Spróbuj ponownie|Try again/ });

// Opens a page while `broken` cannot be loaded, and looks at every page it opens after that.
// The answer comes from `state.answer` until it is `undefined`.
async function openBroken(t, template, url, broken, answer) {
    const state = { answer, asked: 0, opened: [] };
    const page = await openAccount(t, template, url, {}, (method, path) => {
        if (path === broken) {
            state.asked++;
            return state.answer?.();
        }
    });
    page.on('request', r => r.isNavigationRequest() && state.opened.push(r.url()));
    return { page, state };
}

const databaseError = () => json({ error: 'Database', message: 'technical text' }, 500);

for (const [template, url, broken, ready] of [
    ['account', '/account', '/oidc/sessioninfo', page => page.getByText('rodzic@example.com')],
    ['account', '/account', '/users/u1', page => page.getByText('rodzic@example.com')],
    ['admin', '/admin', '/oidc/sessioninfo', page => page.locator('nav')],
    [
        'device',
        '/device?code=K7QM2XPD',
        '/oidc/sessioninfo',
        page => page.locator('input[name=userCode]'),
    ],
]) {
    for (const [name, answer, expected] of [
        ['500', databaseError, SERVER],
        ['502', badGateway, SERVER],
        ['no network', () => 'offline', OFFLINE],
        ['429', tooMany, TOO_MANY],
    ]) {
        test(`${url}, ${name} for ${broken}: told on the page, which can try again`, async t => {
            const { page, state } = await openBroken(t, template, url, broken, answer);
            await alert(page).filter({ hasText: expected }).waitFor();
            // neither reloads itself nor sends away to the login
            await page.waitForTimeout(500);
            assert.equal(state.asked, 1);

            await retry(page).click();
            await page.waitForFunction(() => !document.querySelector('button[disabled]'));
            await alert(page).filter({ hasText: expected }).waitFor();
            assert.equal(state.asked, 2);
            assert.doesNotMatch(await page.locator('body').innerText(), /technical text/);

            state.answer = undefined;
            await retry(page).click();
            await ready(page).first().waitFor();
            assert.equal(await alert(page).count(), 0);
            assert.deepEqual(state.opened, []);
        });
    }
}

for (const [template, url] of [
    ['account', '/account'],
    ['admin', '/admin'],
    ['device', '/device'],
]) {
    test(`${url} without a session still goes to the login`, async t => {
        const { page } = await openBroken(t, template, url, '/oidc/sessioninfo', () =>
            json({ error: 'Unauthorized', message: 'x' }, 401),
        );
        await sentToLogin(page);
    });
}

// The way back from the login. `answers` has what the server says to each of the two requests, the
// default is a login that works.
async function openCallback(t, answers, query = 'code=used-once&state=account', tpl = {}) {
    const seen = { token: 0, xsrf: 0, opened: [] };
    const api = (method, path) => {
        if (path === '/oidc/token') {
            seen.token++;
            return (answers.token ?? (() => json({ access_token: 'a' })))();
        }
        if (path === '/oidc/sessioninfo/xsrf') {
            seen.xsrf++;
            return (answers.xsrf ?? (() => json({ csrf_token: 'c' })))();
        }
    };
    const page = await open(t, 'oidc/callback', `/oidc/callback?${query}`, api, { tpl });
    page.on('request', r => r.isNavigationRequest() && seen.opened.push(r.url()));
    return { page, seen };
}

const opened = async (page, seen) => {
    for (let i = 0; i < 80 && !seen.opened.length; i++) {
        await page.waitForTimeout(100);
    }
    assert.equal(seen.opened.length, 1);
    return new URL(seen.opened[0]);
};
const failed = page => page.getByRole('heading', { name: 'Nie udało się zalogować' }).waitFor();
const backToLogin = page => page.getByRole('button', { name: 'Wróć do logowania' });
const FROM_START = /Zacznij jeszcze raz od logowania\./;
const refused = () => json({ error: 'Unauthorized', message: 'technical text' }, 401);
const cutOff = () => ({ status: 200, contentType: 'application/json', body: '{"access' });

for (const [name, answer, expected] of [
    ['500', databaseError, SERVER],
    ['502', badGateway, SERVER],
    ['empty 500', () => ({ status: 500, body: '' }), SERVER],
    ['no network', () => 'offline', OFFLINE],
    ['429', tooMany, TOO_MANY],
    ['cut off 200', cutOff, /Coś poszło nie tak\./],
    ['used code', refused, FROM_START],
]) {
    test(`callback, ${name} for the code: only a new login, never the same code`, async t => {
        const { page, seen } = await openCallback(t, { token: answer });
        await failed(page);
        await alert(page).filter({ hasText: expected }).waitFor();
        assert.doesNotMatch(
            await page.locator('body').innerText(),
            /Database|Unauthorized|technical text|Bad gateway/,
        );
        assert.equal(await retry(page).count(), 0);
        // nothing happens by itself
        await page.waitForTimeout(500);
        assert.deepEqual(seen, { token: 1, xsrf: 0, opened: [] });

        await backToLogin(page).click();
        const url = await opened(page, seen);
        assert.equal(url.pathname, '/auth/v1/oidc/authorize');
        assert.equal(url.searchParams.get('state'), 'account');
        assert.equal(url.searchParams.get('code'), null);
        assert.equal(seen.token, 1);
    });
}

for (const [name, answer, expected] of [
    ['500', databaseError, SERVER],
    ['502', badGateway, SERVER],
    ['no network', () => 'offline', OFFLINE],
    ['429', tooMany, TOO_MANY],
    ['cut off 200', cutOff, /Coś poszło nie tak\./],
]) {
    test(`callback, ${name} after the code: tries again without the code`, async t => {
        const answers = { xsrf: answer };
        const { page, seen } = await openCallback(t, answers);
        await failed(page);
        await alert(page).filter({ hasText: expected }).waitFor();
        assert.equal(await backToLogin(page).count(), 0);

        await retry(page).click();
        await page.waitForFunction(() => !document.querySelector('button[disabled]'));
        await alert(page).filter({ hasText: expected }).waitFor();
        assert.deepEqual(seen, { token: 1, xsrf: 2, opened: [] });

        answers.xsrf = undefined;
        await retry(page).click();
        assert.equal((await opened(page, seen)).pathname, '/auth/v1/account');
        assert.equal(seen.token, 1);
    });
}

test('callback: a refused session needs a new login', async t => {
    const { page, seen } = await openCallback(t, { xsrf: refused });
    await alert(page).filter({ hasText: FROM_START }).waitFor();
    assert.equal(await retry(page).count(), 0);
    await backToLogin(page).click();
    assert.equal((await opened(page, seen)).pathname, '/auth/v1/oidc/authorize');
});

test('callback: without a code there is a way to the login', async t => {
    const { page, seen } = await openCallback(t, {}, 'x=1');
    await alert(page).filter({ hasText: FROM_START }).waitFor();
    assert.equal(seen.token, 0);
    await backToLogin(page).click();
    assert.equal((await opened(page, seen)).searchParams.get('state'), 'account');
});

for (const [state, target] of [
    ['account', '/auth/v1/account'],
    ['admin', '/auth/v1/admin/users'],
    ['device?code=K7QM2XPD', '/auth/v1/device?code=K7QM2XPD'],
]) {
    test(`callback: "${state}" is kept, with and without an error`, async t => {
        const query = `code=used-once&state=${encodeURIComponent(state)}`;
        const good = await openCallback(t, {}, query);
        const url = await opened(good.page, good.seen);
        assert.equal(url.pathname + url.search, target);
        assert.deepEqual([good.seen.token, good.seen.xsrf], [1, 1]);

        const bad = await openCallback(t, { token: databaseError }, query);
        await backToLogin(bad.page).click();
        assert.equal((await opened(bad.page, bad.seen)).searchParams.get('state'), state);
    });
}

// The server answers with a 401 and this page if there is no valid session.
for (const [query, state] of [
    ['', 'account'],
    ['code=not-used&state=account', 'account'],
    ['code=not-used&state=admin', 'admin'],
    ['code=not-used&state=device%3Fcode%3DK7QM2XPD', 'device?code=K7QM2XPD'],
]) {
    test(`callback without a session, "${query}": a new login, the code is not sent`, async t => {
        const tpl = { tpl_status_code: '401 Unauthorized' };
        const { page, seen } = await openCallback(t, {}, query, tpl);
        await failed(page);
        await alert(page).filter({ hasText: FROM_START }).waitFor();
        await page.locator('header.santu-header').waitFor();
        assert.doesNotMatch(await page.locator('body').innerText(), /401|Unauthorized/);
        assert.equal(await retry(page).count(), 0);
        // nothing happens by itself
        await page.waitForTimeout(500);
        assert.deepEqual(seen, { token: 0, xsrf: 0, opened: [] });

        await backToLogin(page).click();
        const url = await opened(page, seen);
        assert.equal(url.pathname, '/auth/v1/oidc/authorize');
        assert.equal(url.searchParams.get('state'), state);
        assert.equal(url.searchParams.get('code'), null);
        assert.equal(seen.token, 0);
    });
}

// Error pages with a status 4xx. Only an unknown address says that the page does not exist.
const UNKNOWN = ['404 Not Found', 'This page does not exist'];
const NO_ROWS = ['404 Not Found', 'no rows returned'];
const START_AGAIN = ['Coś poszło nie tak', /Zacznij jeszcze raz od logowania\./, 'Zaloguj się'];
const NOT_FOUND = [
    'Nie ma takiej strony',
    /Sprawdź adres albo przejdź do swojego konta\./,
    'Przejdź do konta',
];
const OLD_LINK = 'Ten link już nie działa';
const ACCOUNT = '/auth/v1/account';
for (const [template, url, [status, text], [title, lead, button], href, lang] of [
    ['error', '/nope', UNKNOWN, NOT_FOUND, ACCOUNT],
    ['error/error', '/account/', UNKNOWN, NOT_FOUND, ACCOUNT],
    ['error/error/error/error', '/a/b/c/d', UNKNOWN, NOT_FOUND, ACCOUNT],
    [
        'error',
        '/nope',
        UNKNOWN,
        ['Page not found', /Check the address or go to your account\./, 'Go to your account'],
        ACCOUNT,
        'en',
    ],
    // an unknown client, a wrong request, the "this was not me" link
    ['error/error', '/oidc/authorize?client_id=nope', NO_ROWS, START_AGAIN, ACCOUNT],
    ['error/error', '/oidc/authorize?x=1', ['400 Bad Request', 'x'], START_AGAIN, ACCOUNT],
    [
        'error/error/error/error',
        '/users/u1/revoke/code',
        ['404 Not Found', 'Code not found'],
        START_AGAIN,
        ACCOUNT,
    ],
    [
        'error/error/error/error',
        '/users/u1/reset/code',
        NO_ROWS,
        [OLD_LINK, /Podaj swój e-mail/, 'Wyślij nowy link'],
        '/auth/v1/users/password_reset',
    ],
    [
        'error/error/error/error',
        '/users/u1/email_confirm/code',
        NO_ROWS,
        [OLD_LINK, /Zmień adres e-mail jeszcze raz/, 'Przejdź do konta'],
        ACCOUNT,
    ],
]) {
    test(`error page for ${url}, ${status}, ${text}, ${lang ?? 'pl'}: ${title}`, async t => {
        const tpl = { tpl_status_code: status, tpl_error_text: text };
        const page = await open(t, template, url, () => undefined, { tpl, lang });
        await page.getByRole('heading', { name: title }).waitFor();
        await page.getByText(lead).waitFor();
        await page.locator('header.santu-header').waitFor();
        assert.equal(await retry(page).count(), 0);
        assert.equal(await page.locator('main a').count(), 1);
        assert.equal(
            await page.getByRole('link', { name: button, exact: true }).getAttribute('href'),
            href,
        );
        if (title === NOT_FOUND[0] || lang) {
            assert.equal(await page.title(), `${title} • SantuOS ID`);
        }
    });
}

// The server sends this page instead of the one that was opened, while the database is down. The
// theme comes from the database as well, so it is missing here, like in all of these tests.
for (const [template, url] of [
    ['error', '/account'],
    ['error', '/admin'],
    ['error/error', '/oidc/logout'],
    ['error/error/error', '/admin/config/argon2'],
]) {
    for (const [colorScheme, background] of [
        ['light', 'rgb(249, 248, 245)'],
        ['dark', 'rgb(9, 17, 21)'],
    ]) {
        test(`error page for ${url}, ${colorScheme}: readable and can try again`, async t => {
            const tpl = {
                tpl_status_code: '500 Internal Server Error',
                tpl_error_text: 'technical text',
            };
            const page = await open(t, template, url, () => undefined, { tpl, colorScheme });
            await page.getByText(SERVER).waitFor();
            assert.doesNotMatch(await page.locator('body').innerText(), /technical text/);
            await page.locator('header.santu-header').waitFor();
            const color = locator => locator.evaluate(e => getComputedStyle(e).backgroundColor);
            assert.equal(await color(page.locator('body')), background);
            assert.equal(await color(retry(page)), 'rgb(255, 193, 69)');

            const reload = page.waitForRequest(r => r.isNavigationRequest());
            await retry(page).click();
            assert.equal(new URL((await reload).url()).pathname, `/auth/v1${url}`);
        });
    }
}
