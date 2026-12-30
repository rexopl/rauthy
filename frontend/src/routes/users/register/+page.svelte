<script lang="ts">
    import Button from '$lib5/button/Button.svelte';
    import {
        IS_DEV,
        PKCE_VERIFIER,
        REDIRECT_URI,
        TPL_AUTH_PROVIDERS,
        TPL_RESTRICTED_EMAIL_DOMAIN,
        TPL_USER_VALUES_CONFIG,
    } from '$utils/constants';
    import Input from '$lib5/form/Input.svelte';
    import SantuPage from '$lib5/SantuPage.svelte';
    import { registerError, useSantu } from '$lib5/santuText';
    import { useI18n } from '$state/i18n.svelte';
    import Template from '$lib5/Template.svelte';
    import { useParam } from '$state/param.svelte';
    import Form from '$lib5/form/Form.svelte';
    import {
        PATTERN_ALNUM,
        PATTERN_CITY,
        PATTERN_PHONE,
        PATTERN_STREET,
        PATTERN_USER_NAME,
    } from '$utils/patterns';
    import type { NewUserRegistrationRequest } from '$api/types/register.ts';
    import { fetchGet, fetchPost } from '$api/fetch';
    import type { ToSLatestResponse } from '$api/types/tos';
    import { fetchSolvePow } from '$utils/pow';
    import TosAccept from '$lib/TosAccept.svelte';
    import type { UserValuesConfig } from '$api/templates/UserValuesConfig';
    import InputDateTimeCombo from '$lib/form/InputDateTimeCombo.svelte';
    import type { UserValuesRequest } from '$api/types/user';
    import type { AuthProviderTemplate } from '$api/templates/AuthProvider';
    import ButtonAuthProvider from '$lib/ButtonAuthProvider.svelte';
    import { generateNonce, generatePKCE } from '$utils/pkce';
    import type { ProviderLoginRequest } from '$api/types/auth_provider';
    import { execProviderLogin } from '$utils/login';
    import { fetchTimezones, genKey, saveCsrfToken } from '$utils/helpers';
    import type { SessionInfoResponse } from '$api/types/session';

    const widthM = 'var(--santu-m)';
    const widthL = 'var(--santu-l)';

    let t = useI18n();
    let s = useSantu();

    let refEmail: undefined | HTMLInputElement = $state();
    let refName: undefined | HTMLInputElement = $state();

    let restrictedDomain = $state('');
    let config: undefined | UserValuesConfig = $state();
    let redirectUri = useParam('redirect_uri');
    let providers: AuthProviderTemplate[] = $state([]);

    let isLoading = $state(false);
    let err = $state('');
    let errRaw = $state('');
    let success = $state(false);
    let isAddressChange = $state(false);

    let tos: undefined | ToSLatestResponse = $state();
    let noTosExists = $state(false);
    let usernameExists = $state(false);

    let values: NewUserRegistrationRequest = $state({
        email: '',
        pow: '',
    });

    let action = $derived(IS_DEV ? '/auth/v1/dev/register' : '/auth/v1/users/register');

    // Apps like the Chat show their own steps and pass their own `redirect_uri`.
    let isFromApp = $derived.by(() => {
        let uri = redirectUri.get();
        if (!uri) {
            return false;
        }
        try {
            let origin = new URL(uri, window.location.origin).origin;
            return origin !== window.location.origin && origin !== 'https://id.santuos.com';
        } catch {
            return true;
        }
    });

    $effect(() => {
        // wait for the config, because a skipped field would show up as invalid right away
        if (config && (config.given_name !== 'required' || refName)) {
            (isAddressChange ? refEmail : (refName ?? refEmail))?.focus();
        }
    });

    $effect(() => {
        if (config) {
            if (config.preferred_username.preferred_username === 'required') {
                values.preferred_username = '';
            }
            if (config.given_name === 'required') {
                values.given_name = '';
            }
            if (config.family_name === 'required') {
                values.family_name = '';
            }

            let uv: UserValuesRequest = {};
            if (config.birthdate === 'required') {
                uv.birthdate = '';
            }
            if (config.tz !== 'hidden') {
                uv.tz = 'UTC';
            }
            if (config.street === 'required') {
                uv.street = '';
            }
            if (config.zip === 'required') {
                uv.zip = '';
            }
            if (config.city === 'required') {
                uv.city = '';
            }
            if (config.country === 'required') {
                uv.country = '';
            }
            if (config.phone === 'required') {
                uv.phone = '';
            }

            for (let v of Object.keys(uv)) {
                if (v !== undefined) {
                    values.user_values = uv;
                    break;
                }
            }
        }
    });

    // The time zone is not asked for here, it can be changed in the account.
    async function browserTimezone(): Promise<string> {
        try {
            let tz = Intl.DateTimeFormat().resolvedOptions().timeZone;
            if (tz && (await fetchTimezones()).includes(tz)) {
                return tz;
            }
        } catch (error) {
            console.error(error);
        }
        return 'UTC';
    }

    function onChangeAddress() {
        isAddressChange = true;
        success = false;
    }

    async function createSession() {
        let res = await fetchPost<SessionInfoResponse>('/auth/v1/oidc/session');
        if (res.status === 200) {
            // noop - 200 means we already have a valid session
        } else if (res.body?.csrf_token) {
            saveCsrfToken(res.body.csrf_token);
        } else {
            console.error(res.error);
        }
    }

    async function fetchTos() {
        tos = undefined;
        noTosExists = false;

        let res = await fetchGet<ToSLatestResponse>('/auth/v1/tos/latest');
        if (res.body) {
            tos = res.body;
        } else if (res.status === 204) {
            noTosExists = true;
        } else if (res.status === 429 || !res.status) {
            err = res.error?.message || '';
        }
    }

    async function providerLogin(id: string) {
        let pkce = await generatePKCE();
        if (!pkce) {
            return;
        }

        // PKCE + nonce for the account login AFTER the provider login succeeds
        localStorage.setItem(PKCE_VERIFIER, pkce.verifier);
        // If we were able to generate PKCE, nonce generation will always succeed as well.
        // `genKey()` is just a fallback to make TS happy.
        let nonce = generateNonce() || genKey(64);
        const redirect_uri = `${window.location.origin}${REDIRECT_URI}`;

        isLoading = true;

        let payload: ProviderLoginRequest = {
            email: undefined,
            client_id: 'rauthy',
            redirect_uri,
            scopes: ['openid', 'profile', 'email'],
            state: 'account',
            nonce,
            code_challenge: pkce.challenge,
            code_challenge_method: 'S256',
            provider_id: id,
            pkce_challenge: '',
            pow: '',
        };

        // provider login will fail without a session in at least init state
        await createSession();

        let errMsg = await execProviderLogin(payload);
        err = errMsg || '';
        isLoading = false;
    }

    async function onSubmit(form: HTMLFormElement, params: URLSearchParams) {
        success = false;
        err = '';

        if (!values.email) {
            return;
        }

        if (restrictedDomain && !values.email.endsWith(restrictedDomain)) {
            err = s.regDomain(restrictedDomain);
            return;
        }

        await fetchTos();

        if (tos) {
            // noop
        } else if (noTosExists) {
            await submitRegistration();
        } else {
            console.error('logic error in ToS fetch / accept');
        }
    }

    async function submitRegistration() {
        isLoading = true;

        values.pow = (await fetchSolvePow()) || '';
        values.redirect_uri = redirectUri.get();
        if (values.user_values?.tz) {
            values.user_values.tz = await browserTimezone();
        }

        const res = await fetchPost(action, values);
        if (res.error) {
            let error = res.error.message || 'Error';
            if (res.status === 429 || !res.status) {
                err = error;
            } else if (error.includes('UNIQUE constraint')) {
                if (error.includes('email')) {
                    err = t.register.alreadyRegisteredEmail;
                } else {
                    err = t.register.alreadyRegisteredUsername;
                }
            } else {
                err = registerError(error);
                errRaw = error;
            }
        } else {
            err = '';
            success = true;
        }

        isLoading = false;
    }
</script>

<svelte:head>
    <title>{s?.registerTitle || 'Register'} • SantuOS ID</title>
</svelte:head>

<Template id={TPL_RESTRICTED_EMAIL_DOMAIN} bind:value={restrictedDomain} />
<Template id={TPL_USER_VALUES_CONFIG} bind:value={config} />
<Template id={TPL_AUTH_PROVIDERS} bind:value={providers} />

<SantuPage title={success ? s.mailTitle : s.registerTitle} steps={!isFromApp}>
    {#if success}
        <p class="santu-lead" role="status">{s.registerSent} <b>{values.email}</b>.</p>
        <p class="santu-hint">{s.spam}</p>
        <div class="santu-actions">
            {#if isFromApp && values.redirect_uri}
                <!-- the server has accepted this address with the registration -->
                <a class="santu-btn" href={values.redirect_uri}>{s.backToApp}</a>
            {/if}
            <Button level={isFromApp ? 3 : 2} onclick={onChangeAddress}>{s.changeAddress}</Button>
        </div>
    {:else}
        {#if restrictedDomain}
            <p>
                {t.register.domainRestricted}. {t.register.domainAllowed}
                <b>@{restrictedDomain}</b>
            </p>
        {/if}

        <Form {action} {onSubmit}>
            {#if values.given_name !== undefined}
                <div class="santu-field">
                    <Input
                        bind:ref={refName}
                        name="given_name"
                        autocomplete="given-name"
                        label={s.firstName}
                        placeholder={s.firstName}
                        errMsg={s.firstNameInvalid}
                        width={widthM}
                        bind:value={values.given_name}
                        pattern={PATTERN_USER_NAME}
                        required
                    />
                    <p class="santu-hint">{s.firstNameHint}</p>
                </div>
            {/if}
            {#if values.family_name !== undefined}
                <Input
                    name="family_name"
                    autocomplete="family-name"
                    label={t.account.familyName}
                    placeholder={t.account.familyName}
                    width={widthM}
                    bind:value={values.family_name}
                    pattern={PATTERN_USER_NAME}
                    required
                />
            {/if}
            {#if values.preferred_username !== undefined}
                <Input
                    name="preferred_username"
                    autocomplete="off"
                    label={t.account.preferredUsername.preferredUsername}
                    placeholder={t.account.preferredUsername.preferredUsername}
                    width={widthM}
                    bind:value={values.preferred_username}
                    required
                    isError={usernameExists}
                    errMsg={usernameExists
                        ? t.account.preferredUsername.notAvailable
                        : config?.preferred_username.pattern_hint}
                    pattern={config?.preferred_username.pattern_html}
                    onInput={() => (usernameExists = false)}
                />
            {/if}
            <Input
                bind:ref={refEmail}
                typ="email"
                name="email"
                autocomplete="email"
                label={s.email}
                placeholder={s.email}
                errMsg={s.emailInvalid}
                width={widthL}
                bind:value={values.email}
                required
            />
            {#if values.user_values?.birthdate !== undefined}
                <InputDateTimeCombo
                    name="birthdate"
                    label={t.account.birthdate}
                    bind:value={values.user_values.birthdate}
                    required
                    withDelete
                />
            {/if}
            {#if values.user_values?.street !== undefined}
                <Input
                    name="street"
                    autocomplete="street-address"
                    label={t.account.street}
                    placeholder={t.account.street}
                    width={widthL}
                    bind:value={values.user_values.street}
                    required
                    maxLength={48}
                    pattern={PATTERN_STREET}
                />
            {/if}
            {#if values.user_values?.zip !== undefined}
                <Input
                    name="zip"
                    autocomplete="postal-code"
                    label={t.account.zip}
                    placeholder={t.account.zip}
                    width={widthM}
                    bind:value={values.user_values.zip}
                    required
                    maxLength={24}
                    pattern={PATTERN_ALNUM}
                />
            {/if}
            {#if values.user_values?.city !== undefined}
                <Input
                    name="city"
                    autocomplete="address-level2"
                    label={t.account.city}
                    placeholder={t.account.city}
                    width={widthM}
                    bind:value={values.user_values.city}
                    required
                    maxLength={48}
                    pattern={PATTERN_CITY}
                />
            {/if}
            {#if values.user_values?.country !== undefined}
                <Input
                    name="country"
                    autocomplete="country"
                    label={t.account.country}
                    placeholder={t.account.country}
                    width={widthM}
                    bind:value={values.user_values.country}
                    required
                    maxLength={48}
                    pattern={PATTERN_CITY}
                />
            {/if}
            {#if values.user_values?.phone !== undefined}
                <Input
                    name="phone"
                    autocomplete="tel"
                    label={t.account.phone}
                    placeholder={t.account.phone}
                    width={widthM}
                    bind:value={values.user_values.phone}
                    required
                    maxLength={32}
                    pattern={PATTERN_PHONE}
                />
            {/if}

            {#if err}
                <div class="santu-err" role="alert">{err}</div>
                <!-- the server text is only of use if we have no better sentence for it -->
                {#if err === s.regFailed}
                    <details>
                        <summary>{s.details}</summary>
                        <p class="santu-hint santu-break">{errRaw}</p>
                    </details>
                {/if}
            {/if}

            <div class="santu-actions">
                <Button type="submit" {isLoading}>{s.sendLink}</Button>
                <a class="santu-link" href="/auth/v1/account">{s.haveAccount}</a>
            </div>

            {#if providers.length > 0}
                <div class="santu-field">
                    <p class="santu-hint">{t.register.orRegisterWith}:</p>
                    <div class="santu-actions">
                        {#each providers as provider (provider.id)}
                            <ButtonAuthProvider
                                ariaLabel={`${t.register.orRegisterWith}: ${provider.name}`}
                                {provider}
                                onclick={() => providerLogin(provider.id)}
                                {isLoading}
                            />
                        {/each}
                    </div>
                </div>
            {/if}
        </Form>
    {/if}

    {#if tos}
        <TosAccept
            {tos}
            forceAccept
            onToSAccept={submitRegistration}
            onToSCancel={() => (tos = undefined)}
            skipRequest
        />
    {/if}
</SantuPage>
