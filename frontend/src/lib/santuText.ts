import { useLang } from '$state/language.svelte';

// SantuOS ID wording for the login, registration and password pages. It lives outside of the
// upstream i18n files to keep Rauthy updates simple. Other languages fall back to English.
const pl = {
    // frame
    system: 'System',
    search: 'Wyszukiwarka',
    messenger: 'Komunikator',
    family: 'Rodzina',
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
    // errors
    linkTitle: 'Ten link już nie działa',
    linkLead: 'Mógł wygasnąć albo ktoś go już użył. Podaj swój e-mail, a\u00a0wyślemy nowy.',
    linkButton: 'Wyślij nowy link',
    linkEmailLead:
        'Mógł wygasnąć albo ktoś go już użył. Zmień adres e-mail jeszcze raz na stronie konta.',
    errorTitle: 'Coś poszło nie tak',
    errorLead: 'Zacznij jeszcze raz od logowania.',
    errorServer: 'Serwer ma teraz kłopot. Spróbuj ponownie za chwilę.',
    retry: 'Spróbuj ponownie',
    details: 'Szczegóły błędu',
};

const en: typeof pl = {
    system: 'System',
    search: 'Search',
    messenger: 'Messenger',
    family: 'Family',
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
    linkTitle: 'This link no longer works',
    linkLead:
        'It may have expired or been used already. Enter your email and we will send a new one.',
    linkButton: 'Send a new link',
    linkEmailLead:
        'It may have expired or been used already. Change your email once more on the account page.',
    errorTitle: 'Something went wrong',
    errorLead: 'Start again from the sign-in page.',
    errorServer: 'The server has a problem right now. Try again in a moment.',
    retry: 'Try again',
    details: 'Error details',
};

export function useSantu(): typeof pl {
    return useLang() === 'pl' ? pl : en;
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
