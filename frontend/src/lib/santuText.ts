import { useLang } from '$state/language.svelte';
import { isOfflineMessage, isTooManyMessage } from './santuErrors';

// No comma in any of them, because the name of a device must not contain one.
const longDate = (ts: number, locale: string) =>
    new Date(ts * 1000).toLocaleDateString(locale, {
        day: 'numeric',
        month: 'long',
        year: 'numeric',
    });

// SantuOS ID wording for the pages outside of the account and admin areas. It lives outside of the
// upstream i18n files to keep Rauthy updates simple. Other languages fall back to English.
const pl = {
    // frame
    system: 'System',
    search: 'Wyszukiwarka',
    messenger: 'Komunikator',
    family: 'Rodzina',
    account: 'Twoje konto',
    home: 'SantuOS, strona główna',
    menu: 'Menu',
    footer: 'Stopka',
    tagline: 'SantuOS ID: jedno konto rodzica. Wersja alfa.',
    privacy: 'Polityka prywatności',
    terms: 'Regulamin',
    safety: 'Bezpieczeństwo',
    contact: 'Kontakt',
    // registration steps
    step: 'Krok 1 z 3',
    steps: ['Twoje konto', 'Dziecko', 'Komputer dziecka'],
    // shared
    email: 'E-mail',
    emailInvalid: 'Wpisz adres e-mail, np. rodzic@example.com.',
    password: 'Hasło',
    signIn: 'Zaloguj się',
    signUp: 'Załóż konto',
    toSignIn: 'Wróć do logowania',
    toAccount: 'Przejdź do konta',
    haveAccount: 'Mam już konto',
    sendLink: 'Wyślij mi link',
    changeAddress: 'Zmień adres',
    cancel: 'Anuluj',
    spam: 'Nie ma go? Zajrzyj do spamu.',
    // login
    client: 'Logujesz się do:',
    forgot: 'Nie pamiętam hasła',
    passkey: 'Zaloguj się kluczem dostępu',
    or: 'Albo zaloguj się przez:',
    needsMfa:
        'Ta aplikacja wymaga drugiego zabezpieczenia. Wejdź na swoje konto i\u00a0dodaj klucz dostępu.',
    passkeyMissing:
        'Nie udało się użyć klucza dostępu. Wpisz swój e-mail i\u00a0zaloguj się po kolei.',
    badLogin: 'E-mail lub hasło się nie zgadza. Wpisz je jeszcze raz.',
    sessionGone: 'Strona czekała zbyt długo. Odśwież ją i\u00a0zaloguj się ponownie.',
    // waiting for the passkey
    passkeyWindow: 'Okno z\u00a0prośbą pokaże przeglądarka albo telefon.',
    // password link
    resetTitle: 'Ustaw nowe hasło',
    resetLead: 'Podaj e-mail swojego konta. Wyślemy Ci link.',
    mailTitle: 'Sprawdź pocztę',
    resetSent: 'Jeśli mamy konto z tym adresem, link do ustawienia hasła jest już w\u00a0mailu:',
    // registration
    registerTitle: 'Załóż konto rodzica',
    firstName: 'Twoje imię',
    firstNameHint: 'Dziecko zobaczy je w\u00a0Czacie. Później możesz je zmienić, np. na „Mama”.',
    firstNameInvalid: 'Wpisz imię, np. Ola.',
    registerSent: 'Link do ustawienia hasła jest w\u00a0mailu na adres',
    backToApp: 'Wróć do aplikacji',
    movingOn: 'Za chwilę ta strona sama przejdzie dalej.',
    // set password
    newPasswordTitle: 'Ustaw hasło',
    repeat: 'Powtórz hasło',
    generate: 'Wygeneruj hasło',
    savePassword: 'Zapisz i\u00a0zaloguj się',
    weak: 'To hasło jest za słabe. Popraw punkty na czerwono.',
    usePasskey: 'Wolę klucz dostępu zamiast hasła',
    usePassword: 'Wolę hasło',
    passkeyTitle: 'Dodaj klucz dostępu',
    passkeyLead: 'Zalogujesz się odciskiem palca, twarzą albo PIN-em urządzenia, bez hasła.',
    passkeyMore: 'Więcej o\u00a0kluczach dostępu:',
    savePasskey: 'Dodaj klucz',
    passwordDone: 'Hasło gotowe',
    passkeyDone: 'Klucz dostępu gotowy',
    // logout
    logoutTitle: 'Chcesz się wylogować?',
    logoutLead: 'Zakończysz sesję SantuOS ID w\u00a0tej przeglądarce.',
    logout: 'Wyloguj się',
    loggedOutTitle: 'Wylogowano',
    loggedOutLead: 'Sesja SantuOS ID w\u00a0tej przeglądarce jest zakończona.',
    toStart: 'Przejdź do strony głównej',
    // errors
    linkTitle: 'Ten link już nie działa',
    linkLead: 'Mógł wygasnąć albo ktoś go już użył. Podaj swój e-mail, a\u00a0wyślemy nowy.',
    linkButton: 'Wyślij nowy link',
    linkEmailLead:
        'Mógł wygasnąć albo ktoś go już użył. Zmień adres e-mail jeszcze raz na stronie konta.',
    errorTitle: 'Coś poszło nie tak',
    errorLead: 'Zacznij jeszcze raz od logowania.',
    notFoundTitle: 'Nie ma takiej strony',
    notFoundLead: 'Sprawdź adres albo przejdź do swojego konta.',
    errorServer: 'Serwer ma teraz kłopot. Spróbuj ponownie za chwilę.',
    retry: 'Spróbuj ponownie',
    details: 'Szczegóły błędu',
    // start page
    startTitle: 'Konto rodzica',
    // device code
    deviceTitle: 'Połącz urządzenie',
    deviceLead: 'Wpisz kod, który widzisz na urządzeniu.',
    deviceCode: 'Kod z\u00a0urządzenia',
    deviceCodeLength: (n: number) => `Wpisz cały kod (liczba znaków: ${n}).`,
    deviceWrongCode: 'Ten kod nie pasuje albo wygasł. Weź aktualny kod z\u00a0urządzenia.',
    next: 'Dalej',
    deviceAskTitle: 'Dać dostęp urządzeniu?',
    deviceAskLead: 'O co prosi urządzenie z\u00a0kodem',
    deviceAskHint: 'Pozwól tylko wtedy, gdy to Twoje urządzenie i\u00a0masz je przed sobą.',
    allow: 'Pozwól',
    deny: 'Odmów',
    deviceOkTitle: 'Urządzenie ma dostęp',
    deviceOkLead: 'Możesz do niego wrócić. Za chwilę zobaczysz tu swoje konto.',
    deviceNoTitle: 'Dostęp odrzucony',
    deviceNoLead: 'Urządzenie nie dostało dostępu. Możesz zamknąć to okno.',
    scopes: {
        openid: 'Potwierdzenie, kim jesteś',
        profile: 'Imię i\u00a0dane Twojego konta',
        email: 'Adres e-mail',
        groups: 'Grupy, do których należysz',
        address: 'Adres zamieszkania',
        phone: 'Numer telefonu',
        offline_access: 'Stały dostęp, bez ponownego logowania',
    } as Record<string, string>,
    genericError: 'Coś poszło nie tak. Spróbuj ponownie.',
    // device list of the account
    deviceState: 'Stan',
    deviceDisconnected: 'Odłączone',
    deviceUnnamed: (created: number) => `Urządzenie (${longDate(created, 'pl-PL')})`,
    deviceConnecting: 'Urządzenie się łączy…',
    deviceLate:
        'Nowego urządzenia jeszcze nie widać. Odśwież stronę za chwilę. Jeśli nadal go nie będzie, połącz je jeszcze raz z\u00a0nowym kodem.',
    photoAdd: 'Dodaj zdjęcie',
    photoChange: 'Zmień zdjęcie',
    // new e-mail address confirmed
    emailChangedTitle: 'E-mail zmieniony',
    emailChangedLead: 'Od teraz logujesz się adresem',
    emailBefore: 'Poprzedni adres:',
    // "this was not me" link from the new sign-in e-mail
    revokedTitle: 'Wylogowaliśmy Twoje konto',
    revokedLead:
        'Zakończyliśmy logowania w\u00a0przeglądarkach i\u00a0aplikacjach, czasem trwa to chwilę. Odłączyliśmy też urządzenia połączone kodem.',
    revokedPassword:
        'Teraz zmień hasło. Jeśli to samo hasło masz gdzieś indziej, zmień je także tam.',
    revokedDevices:
        'Potem połącz odłączone urządzenia jeszcze raz, nowym kodem. Na komputerze dziecka otwórz Czat i\u00a0kliknij „Rodzic: połącz konto”, jeśli zobaczysz ten przycisk.',
    revokedButton: 'Zaloguj się i\u00a0zmień hasło',
    // return from an external login provider
    signingIn: 'Logowanie…',
    confirmTitle: 'Potwierdź logowanie',
    mfaTitle: 'Potrzebne drugie zabezpieczenie',
    updateTitle: 'Uzupełnij dane konta',
    updateLead: 'Brakuje kilku informacji o\u00a0koncie. Uzupełnij je, żeby się zalogować.',
    signInFailed: 'Nie udało się zalogować',
    notLinked: 'Konto z\u00a0tym adresem już istnieje. Zaloguj się tak jak dotąd.',
    noAccount: 'Nie ma konta z\u00a0tym adresem. Za chwilę wrócimy na początek.',
    callbackGone:
        'Logowanie trwało za długo albo strona została odświeżona. Zacznij od nowa. Za chwilę wrócimy na początek.',
    // open registration errors
    regClosed: 'Nie można teraz zakładać nowych kont. Jeśli masz już konto, zaloguj się.',
    regDomain: (domain: string) =>
        `Konto można założyć tylko z\u00a0adresem kończącym się na @${domain}. Podaj taki e-mail.`,
    regBlocked: 'Tego adresu nie da się użyć. Podaj inny e-mail.',
    regFailed: 'Nie udało się założyć konta. Spróbuj ponownie za chwilę.',
};

const en: typeof pl = {
    system: 'System',
    search: 'Search',
    messenger: 'Messenger',
    family: 'Family',
    account: 'Your account',
    home: 'SantuOS, home page',
    menu: 'Menu',
    footer: 'Footer',
    tagline: 'SantuOS ID: one account for the parent. Alpha version.',
    privacy: 'Privacy policy',
    terms: 'Terms',
    safety: 'Safety',
    contact: 'Contact',
    step: 'Step 1 of 3',
    steps: ['Your account', 'Child', 'Child’s computer'],
    email: 'E-mail',
    emailInvalid: 'Enter an email address, for example parent@example.com.',
    password: 'Password',
    signIn: 'Sign in',
    signUp: 'Create account',
    toSignIn: 'Back to sign-in',
    toAccount: 'Go to your account',
    haveAccount: 'I have an account',
    sendLink: 'Send me a link',
    changeAddress: 'Change address',
    cancel: 'Cancel',
    spam: 'Not there? Check your spam folder.',
    client: 'You are signing in to:',
    forgot: 'Forgot password',
    passkey: 'Sign in with a passkey',
    or: 'Or sign in with:',
    needsMfa:
        'This app needs a second way to confirm it is you. Go to your account and add a passkey.',
    passkeyMissing: 'The passkey could not be used. Enter your email and sign in step by step.',
    badLogin: 'The email or password is not right. Enter them once more.',
    sessionGone: 'This page waited too long. Reload it and sign in again.',
    passkeyWindow: 'Your browser or phone will show a window.',
    resetTitle: 'Set a new password',
    resetLead: 'Enter the email of your account. We will send you a link.',
    mailTitle: 'Check your email',
    resetSent:
        'If we have an account with this address, the link to set your password is in the email to:',
    registerTitle: 'Create a parent account',
    firstName: 'Your first name',
    firstNameHint: 'Your child sees it in Chat. You can change it later, for example to “Mum”.',
    firstNameInvalid: 'Enter your name, for example Ola.',
    registerSent: 'The link to set your password is in the email to',
    backToApp: 'Back to the app',
    movingOn: 'This page will move on by itself in a moment.',
    newPasswordTitle: 'Set a password',
    repeat: 'Repeat the password',
    generate: 'Generate a password',
    savePassword: 'Save and sign in',
    weak: 'This password is too weak. Fix the points shown in red.',
    usePasskey: 'I prefer a passkey instead of a password',
    usePassword: 'I prefer a password',
    passkeyTitle: 'Add a passkey',
    passkeyLead: 'You sign in with a fingerprint, your face or the device PIN, without a password.',
    passkeyMore: 'More about passkeys:',
    savePasskey: 'Add passkey',
    passwordDone: 'Your password is set',
    passkeyDone: 'Your passkey is ready',
    logoutTitle: 'Sign out?',
    logoutLead: 'You will end your SantuOS ID session in this browser.',
    logout: 'Sign out',
    loggedOutTitle: 'Signed out',
    loggedOutLead: 'Your SantuOS ID session in this browser has ended.',
    toStart: 'Go to the start page',
    linkTitle: 'This link no longer works',
    linkLead:
        'It may have expired or been used already. Enter your email and we will send a new one.',
    linkButton: 'Send a new link',
    linkEmailLead:
        'It may have expired or been used already. Change your email once more on the account page.',
    errorTitle: 'Something went wrong',
    errorLead: 'Start again from the sign-in page.',
    notFoundTitle: 'Page not found',
    notFoundLead: 'Check the address or go to your account.',
    errorServer: 'The server has a problem right now. Try again in a moment.',
    retry: 'Try again',
    details: 'Error details',
    startTitle: 'Parent account',
    deviceTitle: 'Connect a device',
    deviceLead: 'Enter the code shown on the device.',
    deviceCode: 'Code from the device',
    deviceCodeLength: (n: number) => `Enter the whole code (${n} characters).`,
    deviceWrongCode: 'This code is wrong or has expired. Take the current code from the device.',
    next: 'Next',
    deviceAskTitle: 'Give this device access?',
    deviceAskLead: 'Requested by the device with code',
    deviceAskHint: 'Allow it only if this is your device and you have it in front of you.',
    allow: 'Allow',
    deny: 'Deny',
    deviceOkTitle: 'The device has access',
    deviceOkLead: 'You can go back to it. Your account will open here in a moment.',
    deviceNoTitle: 'Access denied',
    deviceNoLead: 'The device did not get access. You can close this window.',
    scopes: {
        openid: 'Confirmation of who you are',
        profile: 'Your name and account data',
        email: 'Email address',
        groups: 'The groups you belong to',
        address: 'Home address',
        phone: 'Phone number',
        offline_access: 'Lasting access, without signing in again',
    },
    genericError: 'Something went wrong. Try again.',
    deviceState: 'State',
    deviceDisconnected: 'Disconnected',
    deviceUnnamed: (created: number) => `Device (${longDate(created, 'en-GB')})`,
    deviceConnecting: 'Your device is connecting…',
    deviceLate:
        'The new device is not on the list yet. Reload this page in a moment. If it is still missing, connect it again with a new code.',
    photoAdd: 'Add a photo',
    photoChange: 'Change photo',
    emailChangedTitle: 'Email changed',
    emailChangedLead: 'From now on you sign in with',
    emailBefore: 'Previous address:',
    revokedTitle: 'We signed your account out',
    revokedLead:
        'We ended the sign-ins in browsers and apps, in some it may take a moment. We also disconnected the devices connected with a code.',
    revokedPassword:
        'Change your password now. If you use the same password elsewhere, change it there too.',
    revokedDevices:
        'Then connect the disconnected devices again, with a new code. On your child’s computer, open Chat and click “Parent: connect the account” if you see this button.',
    revokedButton: 'Sign in and change password',
    signingIn: 'Signing in…',
    confirmTitle: 'Confirm the sign-in',
    mfaTitle: 'A second check is needed',
    updateTitle: 'Complete your account',
    updateLead: 'Some account details are missing. Add them to sign in.',
    signInFailed: 'Sign-in failed',
    notLinked: 'An account with this address already exists. Sign in the way you did before.',
    noAccount: 'There is no account with this address. We will take you back to the start.',
    callbackGone:
        'Signing in took too long or the page was reloaded. Start again. We will take you back to the start.',
    regClosed: 'New accounts cannot be created right now. If you already have one, sign in.',
    regDomain: (domain: string) =>
        `An account can only be created with an address ending in @${domain}. Enter such an email.`,
    regBlocked: 'This address cannot be used. Enter a different email.',
    regFailed: 'The account could not be created. Try again in a moment.',
};

export function useSantu(): typeof pl {
    return useLang() === 'pl' ? pl : en;
}

// Why a page has nothing to show. Without a sentence from `santuErrors.ts`, the text of the server is
// a technical one.
export function loadError(res: { status: number; error?: { message: string } }): string {
    const s = useSantu();
    if (res.status >= 500) {
        return s.errorServer;
    }
    return ((!res.status || res.status === 429) && res.error?.message) || s.genericError;
}

// The errors of the open registration (`post_users_register_handle`) are English only.
export function registerError(message: string): string {
    const s = useSantu();
    if (message === 'Open User Registration is disabled') {
        return s.regClosed;
    }
    if (message === 'Domain is blacklisted') {
        return s.regBlocked;
    }
    const domain = /^Domain for the open registration are restricted to '@(.+)'$/.exec(
        message,
    )?.[1];
    return domain ? s.regDomain(domain) : s.regFailed;
}

// The sentence for a failed return from an external login provider. `error` is the technical text.
export function callbackError(error: string): string {
    const s = useSantu();
    if (isTooManyMessage(error) || isOfflineMessage(error)) {
        return error;
    }
    if (error.endsWith('already exists but is not linked to this provider.')) {
        return s.notLinked;
    }
    if (error === 'User not found') {
        return s.noAccount;
    }
    if (error.startsWith('Callback Code not found')) {
        return s.callbackGone;
    }
    return error.startsWith('HTTP 5') ? s.errorServer : s.errorLead;
}

// The password policy as one sentence, for example
// "At least 14 characters, with a lower-case and an upper-case letter and a digit."
export function policyHint(p: {
    length_min: number;
    include_lower_case?: number;
    include_upper_case?: number;
    include_digits?: number;
    include_special?: number;
}): string {
    const isPl = useLang() === 'pl';
    const parts: string[] = [];
    const add = (n: number | undefined, one: string, many: string) => {
        if (n && n > 0) {
            parts.push(n === 1 ? one : `${many} (${n})`);
        }
    };

    if (p.include_lower_case === 1 && p.include_upper_case === 1) {
        parts.push(isPl ? 'mała i\u00a0wielka litera' : 'a lower-case and an upper-case letter');
    } else if (isPl) {
        add(p.include_lower_case, 'mała litera', 'małe litery');
        add(p.include_upper_case, 'wielka litera', 'wielkie litery');
    } else {
        add(p.include_lower_case, 'a lower-case letter', 'lower-case letters');
        add(p.include_upper_case, 'an upper-case letter', 'upper-case letters');
    }
    add(p.include_digits, isPl ? 'cyfra' : 'a digit', isPl ? 'cyfry' : 'digits');
    add(
        p.include_special,
        isPl ? 'znak specjalny' : 'a special character',
        isPl ? 'znaki specjalne' : 'special characters',
    );

    const length = isPl
        ? `Co najmniej ${p.length_min} znaków`
        : `At least ${p.length_min} characters`;
    const last = parts.pop();
    if (!last) {
        return `${length}.`;
    }
    const list = parts.length > 0 ? `${parts.join(', ')} ${isPl ? 'oraz' : 'and'} ${last}` : last;
    return `${length}, ${isPl ? 'w\u00a0tym' : 'with'} ${list}.`;
}
