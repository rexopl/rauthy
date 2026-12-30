// What to say when the server answers an error without JSON, most of all after too many attempts
// (HTTP 429), which is a whole HTML page, or when there is no answer at all. The first one is
// worded like templates/error/429.html.
// No imports: `api/fetch.ts` uses it, and that one is loaded by plain node tests.

const TOO_MANY_PL = 'Za dużo prób. Spróbuj ponownie';
const TOO_MANY_EN = 'Too many attempts. Try again';
const OFFLINE_PL = 'Brak połączenia. Sprawdź internet i spróbuj ponownie.';
const OFFLINE_EN = 'No connection. Check your internet and try again.';

// the largest delay `setTimeout` understands
const MAX_DELAY = 2 ** 31 - 1;

function isPl(): boolean {
    return globalThis.document?.documentElement.lang.toLowerCase().startsWith('pl') ?? false;
}

// `x-retry-not-before` (unix timestamp in seconds) in milliseconds, `undefined` if unusable
function notBefore(headers: Headers): number | undefined {
    const value = headers.get('x-retry-not-before') ?? '';
    const ms = Number(value) * 1000;
    // 8.64e15 is the end of what a `Date` can hold
    return /^\d+$/.test(value) && ms > 0 && ms <= 8.64e15 ? ms : undefined;
}

// Milliseconds until a form may be used again, always fine for `setTimeout`.
// `undefined` if there is nothing to wait for, or nothing is known about it.
export function retryDelay(headers: Headers, now = Date.now()): number | undefined {
    const delay = (notBefore(headers) ?? now) - now;
    return delay > 0 ? Math.min(delay, MAX_DELAY) : undefined;
}

export function tooManyMessage(headers: Headers, now = new Date()): string {
    const pl = isPl();
    const start = pl ? TOO_MANY_PL : TOO_MANY_EN;
    const ms = notBefore(headers);
    if (ms === undefined) {
        return `${start} ${pl ? 'później' : 'later'}.`;
    }

    // local time, rounded up to the full minute, so that it is never too early
    const until = new Date(Math.ceil(ms / 60000) * 60000);
    const locale = pl ? 'pl-PL' : 'en-GB';
    const time = until.toLocaleTimeString(locale, {
        hour: '2-digit',
        minute: '2-digit',
        hourCycle: 'h23',
    });
    let day = '';
    if (until.toDateString() !== now.toDateString()) {
        const date = until.toLocaleDateString(locale, {
            day: 'numeric',
            month: 'long',
            year: until.getFullYear() === now.getFullYear() ? undefined : 'numeric',
        });
        day = pl ? `${date} ` : `on ${date} `;
    }
    return `${start} ${day}${pl ? 'po godzinie' : 'after'} ${time}.`;
}

// for the places which only get the text of an error
export function isTooManyMessage(message: string | undefined): boolean {
    return !!message && (message.startsWith(TOO_MANY_PL) || message.startsWith(TOO_MANY_EN));
}

// for a request which got no answer at all
export function offlineMessage(): string {
    return isPl() ? OFFLINE_PL : OFFLINE_EN;
}

export function isOfflineMessage(message: string | undefined): boolean {
    return message === OFFLINE_PL || message === OFFLINE_EN;
}

export function passkeyNotAddedMessage(): string {
    return isPl()
        ? 'Nie udało się dodać klucza dostępu. Spróbuj ponownie.'
        : 'The passkey could not be added. Try again.';
}

// The message for an error without a readable body. Never the body itself, it may be a whole page.
export function unreadableMessage(status: number, headers: Headers): string {
    if (status === 429) {
        return tooManyMessage(headers);
    }
    // no number for a successful answer which was cut off
    const code = status >= 400 ? ` (HTTP ${status})` : '';
    return isPl()
        ? `Coś poszło nie tak${code}. Spróbuj ponownie.`
        : `Something went wrong${code}. Try again.`;
}
