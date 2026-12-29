// Run with: npm run test:register-error
// The messages are the ones of `post_users_register_handle()` in `src/api/src/users.rs`.
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { after, before, test } from 'node:test';
import { createServer } from 'vite';

let server;
let registerError;
let callbackError;
let useSantu;

before(async () => {
    server = await createServer({
        configFile: false,
        server: { middlewareMode: true, watch: null },
        plugins: [
            {
                name: 'test-lang',
                resolveId: id => (id === '$state/language.svelte' ? '\0lang' : undefined),
                load: id =>
                    id === '\0lang' ? 'export const useLang = () => globalThis.testLang;' : null,
            },
        ],
    });
    ({ registerError, callbackError, useSantu } =
        await server.ssrLoadModule('/src/lib/santuText.ts'));
});

after(async () => {
    await server?.close();
});

const domain = "Domain for the open registration are restricted to '@example.com'";

for (const lang of ['pl', 'en']) {
    test(`known registration errors are translated (${lang})`, () => {
        globalThis.testLang = lang;
        const s = useSantu();
        assert.equal(registerError('Open User Registration is disabled'), s.regClosed);
        assert.equal(registerError('Domain is blacklisted'), s.regBlocked);
        assert.equal(registerError(domain), s.regDomain('example.com'));
        assert.match(registerError(domain), /@example\.com\./);
    });

    test(`unknown registration errors get one general sentence (${lang})`, () => {
        globalThis.testLang = lang;
        const s = useSantu();
        assert.equal(registerError('given `redirect_uri` not allowed'), s.regFailed);
        assert.equal(registerError(''), s.regFailed);
    });
}

for (const lang of ['pl', 'en']) {
    test(`returning from a login provider: a 404 is not always a missing account (${lang})`, () => {
        globalThis.testLang = lang;
        const s = useSantu();
        assert.equal(callbackError('User not found'), s.noAccount);
        assert.equal(callbackError('Callback Code not found - timeout reached?'), s.callbackGone);
        assert.equal(callbackError('something else'), s.errorLead);
        assert.equal(callbackError('HTTP 500: Database error'), s.errorServer);
    });

    test(`an account which is not linked may have no password (${lang})`, () => {
        globalThis.testLang = lang;
        const s = useSantu();
        const error =
            "User with email 'a@example.com' already exists but is not linked to this provider.";
        assert.equal(callbackError(error), s.notLinked);
        assert.doesNotMatch(s.notLinked, /hasłem|password/);
    });
}

test('the server still sends the messages we translate', async () => {
    const rs = await readFile(new URL('../../src/api/src/users.rs', import.meta.url), 'utf8');
    assert.ok(rs.includes('"Open User Registration is disabled"'));
    assert.ok(rs.includes('"Domain is blacklisted"'));
    assert.ok(
        rs.includes('"Domain for the open registration are restricted to \'@{restriction}\'"'),
    );
    const providers = await readFile(
        new URL('../../src/data/src/entity/auth_providers.rs', import.meta.url),
        'utf8',
    );
    assert.ok(providers.includes('"Callback Code not found - timeout reached?"'));
    assert.ok(providers.includes('"User not found"'));
    assert.ok(providers.includes('already exists but is not linked to this provider.'));
});
