<script lang="ts">
    import { normalizeClientUri, saveCsrfToken } from '$utils/helpers';
    import Button from '$lib5/button/Button.svelte';
    import WebauthnRequest from '$lib5/WebauthnRequest.svelte';
    import Input from '$lib5/form/Input.svelte';
    import {
        IS_DEV,
        TPL_AUTH_PROVIDERS,
        TPL_CLIENT_FAVICON_UPDATED,
        TPL_CLIENT_NAME,
        TPL_CLIENT_URL,
        TPL_CSRF_TOKEN,
        TPL_IS_REG_OPEN,
        TPL_LOGIN_ACTION,
        TPL_PASSKEY_REG_TYPE,
        TPL_ATPROTO_ID,
    } from '$utils/constants.js';
    import SantuPage from '$lib5/SantuPage.svelte';
    import { isOfflineMessage, isTooManyMessage, retryDelay } from '$lib5/santuErrors';
    import { useSantu } from '$lib5/santuText';
    import { useI18n } from '$state/i18n.svelte';
    import Template from '$lib5/Template.svelte';
    import { useParam } from '$state/param.svelte';
    import type { AuthProviderTemplate } from '$api/templates/AuthProvider.ts';
    import InputPassword from '$lib5/form/InputPassword.svelte';
    import type { WebauthnAdditionalData } from '$mfa/webauthn/types.ts';
    import { fetchGet, fetchPost, type IResponse } from '$api/fetch';
    import type {
        ActiveOtp,
        CodeChallengeMethod,
        LoginRefreshRequest,
        LoginRequest,
        OtpLoginResponse,
        RequestResetRequest,
        WebauthnLoginResponse,
    } from '$api/types/authorize.ts';
    import Form from '$lib5/form/Form.svelte';
    import ButtonAuthProvider from '$lib5/ButtonAuthProvider.svelte';
    import { onMount } from 'svelte';
    import type { SessionInfoResponse } from '$api/types/session.ts';
    import type { ProviderLoginRequest } from '$api/types/auth_provider.ts';
    import { fetchSolvePow } from '$utils/pow';
    import { PATTERN_ATPROTO_ID } from '$utils/patterns';
    import type { ToSAwaitLoginResponse, ToSLatestResponse } from '$api/types/tos';
    import TosAccept from '$lib/TosAccept.svelte';
    import { execProviderLogin } from '$utils/login';
    import Modal from '$lib/Modal.svelte';
    import Loading from '$lib/Loading.svelte';
    import OtpRequest from '$lib5/OtpRequest.svelte';
    import type { MfaPurpose } from '$api/types/mfa';
    import type { OtpAdditionalData } from '$mfa/otp/types';

    const inputWidth = 'var(--santu-l)';
    // The login session of this page is gone. `error` is `Unauthorized` here like for a wrong
    // password, only the message differs. The server sends these before it looks up any account.
    const SESSION_GONE = ['No valid session', 'Unauthorized Session'];

    let t = useI18n();
    let s = useSantu();

    let authorizeUrl = $derived(IS_DEV ? '/auth/v1/dev/authorize' : '/auth/v1/oidc/authorize');

    let clientId = useParam('client_id').get();
    let clientName = $state('');
    // we can't use undefined to avoid a JSON error in the Template component
    let clientFaviconUpdated = $state(-1);
    let clientUri = $state('');
    let clientUriNormalized = $state('');
    let redirectUri = useParam('redirect_uri').get();
    let nonce = useParam('nonce').get();
    let idpHint = useParam('idp_hint').get();
    let scopes = useParam('scope').get()?.split(' ') || [];
    let fwda = useParam('fwda').get() === 'true' || undefined;

    let refLogin: undefined | HTMLInputElement = $state();
    let refPassword: undefined | HTMLInputElement = $state();

    let stateParam = useParam('state').get();
    let challenge = useParam('code_challenge').get();
    let challengeMethod: CodeChallengeMethod = useParam(
        'code_challenge_method',
    ).get() as CodeChallengeMethod;
    // RFC 8707 resource indicator forwarded into the login request
    let resource = useParam('resource').get();
    let existingMfaUser: undefined | string = $state();
    let providers: AuthProviderTemplate[] = $state([]);
    let mfaPurpose: undefined | MfaPurpose = $state();
    let mfaKind: undefined | 'webauthn' | 'otp' = $state();
    let activeOtps: undefined | ActiveOtp[] = $state();

    let isLoading = $state(false);
    let isAutoRefreshing = $state(false);
    let err = $state('');
    let loginAction = $state('');
    let csrfToken = $state('');
    let needsPassword = $state(false);
    let clientMfaForce = $state(false);
    let showReset = $state(false);
    let emailSuccess = $state(false);
    let tooManyRequests = $state(false);
    let tooManyTimer: undefined | number;
    let emailAfterSubmit = $state('');
    let isRegOpen = $state(false);
    // `webauthn.passkey_reg_type`: without Resident Keys, the Passkey button can never find one
    let passkeyRegType = $state('default resident_key');
    let isPasskeyDiscoverable = $derived(passkeyRegType.split(' ').includes('resident_key'));
    // the error of a failed Passkey button login, to show a hint with it
    let passkeyDiscoverErr = $state('');

    let atprotoId = $state('');
    let atprotoHandle = $state('');

    let isAtproto = $state(false);

    let email = $state(useParam('login_hint').get() || '');
    let password = $state('');
    let showPasswordInput = $derived(
        needsPassword && existingMfaUser !== email && !showReset && !isAtproto,
    );

    let tos: undefined | ToSLatestResponse = $state();
    let tosAcceptCode = $state('');

    let hasAutoLoggedIn = false;
    let showModalUpdate = $state(false);

    $effect(() => {
        if (
            'Refresh' === loginAction &&
            clientId &&
            clientId.length > 0 &&
            redirectUri &&
            redirectUri.length > 0
        ) {
            onRefresh();
        }
    });

    $effect(() => {
        if (!clientId || !Number.isFinite(clientFaviconUpdated) || clientFaviconUpdated < 0) {
            return;
        }

        const favicon = document.head.querySelector<HTMLLinkElement>('link[rel~="icon"]');
        if (!favicon) {
            return;
        }

        const defaultHref = favicon.href;
        favicon.href = `/auth/v1/clients/${clientId}/favicon?updated=${clientFaviconUpdated}`;

        return () => {
            favicon.href = defaultHref;
        };
    });

    $effect(() => {
        refPassword?.focus();
    });

    $effect(() => {
        if (loginAction?.startsWith('MfaLogin ')) {
            let mfaUser = loginAction.replace('MfaLogin ', '');
            email = mfaUser;
            existingMfaUser = mfaUser;
        }
    });

    $effect(() => {
        if (idpHint && providers.length > 0 && !isLoading && !err && !hasAutoLoggedIn) {
            const provider = providers.find(p => p.id === idpHint);
            if (provider) {
                hasAutoLoggedIn = true;
                providerLogin(provider.id);
            }
        }
    });

    $effect(() => {
        if (IS_DEV) {
            // Make sure to create a session manually during dev.
            // In prod, it will be handled automatically during the GET already.
            createSessionDev();
            browserIdDev();
        } else if (csrfToken) {
            saveCsrfToken(csrfToken);
        }
    });

    $effect(() => {
        if (clientUri) {
            clientUriNormalized = normalizeClientUri(clientUri);
        }
    });

    async function createSessionDev() {
        let res = await fetchPost<SessionInfoResponse>('/auth/v1/oidc/session');
        if (res.body?.csrf_token) {
            saveCsrfToken(res.body.csrf_token);
        } else {
            console.error(res.error);
        }
    }

    async function browserIdDev() {
        await fetchPost('/auth/v1/dev/browser_id');
    }

    async function fetchTos() {
        if (!tos) {
            let res = await fetchGet<ToSLatestResponse>('/auth/v1/tos/latest');
            if (res.body) {
                tos = res.body;
            } else if (res.status === 429 || !res.status) {
                err = res.error?.message || '';
            } else if (res.status === 204) {
                console.error('No ToS exists when the user should update');
            }
        }
    }

    function handleShowReset() {
        err = '';
        showReset = true;
        password = '';
    }

    function handleHideReset() {
        err = '';
        emailSuccess = false;
        showReset = false;
    }

    // The button always looks active, so an empty field must explain itself instead.
    function isLoginEmpty(): boolean {
        if (refLogin && !refLogin.value) {
            refLogin.reportValidity();
            refLogin.focus();
            return true;
        }
        return false;
    }

    async function onRefresh() {
        if (!clientId) {
            console.error('clientId is undefined');
            return;
        }
        if (!redirectUri) {
            console.error('redirectUri is undefined');
            return;
        }

        isLoading = true;
        isAutoRefreshing = true;

        const payload: LoginRefreshRequest = {
            client_id: clientId,
            redirect_uri: redirectUri,
            state: stateParam,
            nonce: nonce,
            scopes,
            fwda,
        };
        if (
            challenge &&
            challengeMethod &&
            (challengeMethod === 'plain' || challengeMethod === 'S256')
        ) {
            payload.code_challenge = challenge;
            payload.code_challenge_method = challengeMethod;
        }
        if (resource) {
            payload.resource = resource;
        }

        let res = await fetchPost<undefined | WebauthnLoginResponse | OtpLoginResponse>(
            '/auth/v1/oidc/authorize/refresh',
            payload,
        );
        await handleAuthRes(res);
    }

    function onPasskeyDiscover() {
        mfaKind = 'webauthn';
        mfaPurpose = 'Discover';
    }

    async function onSubmit(
        form?: HTMLFormElement,
        params?: URLSearchParams,
        residentKeyToken?: string,
    ) {
        if (isAtproto) {
            return providerLogin(atprotoId);
        }

        err = '';

        if (!clientId) {
            console.error('clientId is undefined');
            return;
        }
        if (!redirectUri) {
            console.error('redirectUri is undefined');
            return;
        }

        isLoading = true;

        let pow = (await fetchSolvePow()) || '';

        const payload: LoginRequest = {
            email: email || undefined,
            pow,
            client_id: clientId,
            redirect_uri: redirectUri,
            state: stateParam,
            nonce: nonce,
            scopes,
            resident_key_token: residentKeyToken,
            fwda,
        };
        if (
            challenge &&
            challengeMethod &&
            (challengeMethod === 'plain' || challengeMethod === 'S256')
        ) {
            payload.code_challenge = challenge;
            payload.code_challenge_method = challengeMethod;
        }
        if (resource) {
            payload.resource = resource;
        }

        // a Passkey login via Resident Key never needs the password, even if the input is visible
        if (needsPassword && !residentKeyToken && email !== existingMfaUser) {
            if (!password) {
                err = t.authorize.passwordRequired;
                isLoading = false;
                return;
            }
            if (password.length > 256) {
                err = 'max 256';
                isLoading = false;
                return;
            }
            payload.password = password;
        }

        let url = '/auth/v1/oidc/authorize';
        if (IS_DEV) {
            url = '/auth/v1/dev/authorize';
        }

        let res = await fetchPost<
            undefined | WebauthnLoginResponse | ToSAwaitLoginResponse | OtpLoginResponse
        >(url, payload, 'json', 'noRedirect');
        await handleAuthRes(res);
    }

    async function handleAuthRes(
        res?: IResponse<
            undefined | WebauthnLoginResponse | ToSAwaitLoginResponse | OtpLoginResponse
        >,
    ) {
        isLoading = false;
        isAutoRefreshing = false;

        if (!res) {
            console.error('no result in handleAuthRes');
            return;
        }

        // these two answer with what to do next, which may be cut off or not JSON at all
        if ((res.status === 200 || res.status === 206) && !res.body) {
            err = s.genericError;
            return;
        }

        if (res.status === 202) {
            // -> all good
            let loc = res.headers.get('location');
            if (!loc) {
                console.error('location header missing');
                return;
            }
            window.location.replace(loc);
        } else if (res.status === 200) {
            // -> all good, but needs additional MFA validation
            err = '';
            let body = res.body;
            if (body && 'code' in body) {
                mfaPurpose = { Login: body.code as string };
                if ('active_otps' in body) {
                    activeOtps = body.active_otps;
                    mfaKind = 'otp';
                } else {
                    mfaKind = 'webauthn';
                }
            } else {
                console.error(
                    'did not receive a proper OtpLoginResponse or WebauthnLoginResponse after HTTP200',
                );
            }
        } else if (res.status === 205) {
            // -> all good, password only account, user needs to update some values
            showModalUpdate = true;
        } else if (res.status === 206) {
            // login successful, but the user needs to accept updated ToS
            let body = res.body as ToSAwaitLoginResponse;
            tosAcceptCode = body.tos_await_code;
            await fetchTos();
        } else if (res.status === 400) {
            err = res.error?.message || '';
        } else if (res.status === 403) {
            if (res.error?.message.includes('contact your Administrator')) {
                err = t.authorize.clientGroupPrefixForbidden;
            } else if (res.error?.error === 'PasswordRefresh') {
                err = t.authorize.passwordExpired;
            } else {
                // This should really never happen. Forbidden is only returned for g
                // roup prefix mismatch otherwise.
                err = res.error?.message || '';
            }
        } else if (res.status === 406) {
            // 406 -> client forces MFA while the user has none
            err = s.needsMfa;
            clientMfaForce = true;
        } else if (res.status === 429) {
            // 429 -> too many failed logins
            onTooManyRequests(res.headers, res.error?.message || '');
        } else if (res.status !== 401) {
            // every rejected login is a 401 (`post_authorize_handle`), anything else says nothing
            // about the password
            err = res.status >= 500 ? s.errorServer : res.error?.message || s.genericError;
        } else if (SESSION_GONE.includes(res.error?.message || '')) {
            err = s.sessionGone;
        } else if (!needsPassword) {
            // this will happen always if the user does the first try with a password-only account
            // the good thing about this is, that it is a prevention against autofill passwords from the browser
            needsPassword = true;
            emailAfterSubmit = email;
        } else {
            err = s.badLogin;
        }
    }

    function onTooManyRequests(headers: Headers, message: string) {
        err = message;

        // without a known time, nothing would ever unlock the form again
        const delay = retryDelay(headers);
        if (!delay) {
            return;
        }

        tooManyRequests = true;
        email = '';
        password = '';
        needsPassword = false;

        window.clearTimeout(tooManyTimer);
        tooManyTimer = window.setTimeout(() => {
            tooManyRequests = false;
            err = '';
        }, delay);
    }

    function isProviderAtProto(providerId: string): boolean {
        return providerId === atprotoId;
    }

    function onEmailInput() {
        if (isAtproto) {
            return;
        }

        // this will basically remove the password input again if the user was asked to provide
        // a password and afterward changes his email again
        if (needsPassword && emailAfterSubmit !== email) {
            needsPassword = false;
            password = '';
            err = '';
        }
    }

    function providerLogin(id: string) {
        // make sure to reset input fields to not trigger a failing validation
        email = '';
        password = '';

        if (!clientId) {
            console.error('clientId is undefined');
            return;
        }
        if (!redirectUri) {
            console.error('redirectUri is undefined');
            return;
        }

        isLoading = true;

        let payload: ProviderLoginRequest = {
            email: email || undefined,
            client_id: clientId,
            redirect_uri: redirectUri,
            scopes: scopes,
            state: stateParam,
            nonce: nonce,
            code_challenge: challenge,
            code_challenge_method: challengeMethod,
            resource: resource || undefined,
            provider_id: id,
            pkce_challenge: '',
            pow: '',
            fwda,
            ...(isAtproto && { handle: atprotoHandle }),
        };
        execProviderLogin(payload).then(errMsg => {
            err = errMsg || '';
            isLoading = false;
        });
    }

    async function onToSCancel() {
        password = '';
        tosAcceptCode = '';
        tos = undefined;
        isLoading = false;
        mfaKind = undefined;
        mfaPurpose = undefined;
    }

    function onMfaError(error: string) {
        let isAttErr =
            error.includes('certification level') ||
            error.includes('key protection') ||
            error.includes('attachment hint');
        if (isAttErr) {
            console.error(error);
            err = t.account.passkeys.missingAttestation;
        } else {
            err = error;
            // The browser found no Resident Key, or the user cancelled. Both look the same here.
            const isAboutKey = !isTooManyMessage(error) && !isOfflineMessage(error);
            passkeyDiscoverErr = mfaPurpose === 'Discover' && isAboutKey ? error : '';
        }

        // If there is any error with the key, the user should start a new login process
        mfaPurpose = undefined;
        mfaKind = undefined;
    }

    function onMfaSuccess(data?: WebauthnAdditionalData | OtpAdditionalData) {
        if (!data) {
            // will be empty if the user needs to update values
            mfaPurpose = undefined;
            mfaKind = undefined;
            showModalUpdate = true;
            return;
        }

        if ('loc' in data) {
            window.location.replace(data.loc as string);
        } else if ('resident_key_token' in data) {
            mfaPurpose = undefined;
            onSubmit(undefined, undefined, data.resident_key_token as string);
        } else if ('tos_await_code' in data) {
            // login successful, but the user needs to accept updated ToS
            tosAcceptCode = data.tos_await_code as string;
            mfaPurpose = undefined;
            mfaKind = undefined;
            fetchTos();
        }
    }

    async function requestReset() {
        err = '';
        isLoading = true;
        let pow = (await fetchSolvePow()) || '';

        let payload: RequestResetRequest = { email, pow };
        // We don't want a redirect for Rauthy directly. Instead, leave it blank,
        // so that the UI after a successful reset will use a relative redirect to
        // the Account dashboard instead.
        if (clientUri && clientId !== 'rauthy') {
            payload.redirect_uri = encodeURI(clientUri);
        }

        let res = await fetchPost('/auth/v1/users/request_reset', payload);
        if (res.error) {
            err = res.error.message;
        } else {
            emailSuccess = true;
        }

        isLoading = false;
    }

    function toggleAtproto() {
        isAtproto = !isAtproto;
    }
</script>

<svelte:head>
    <title>{s?.signIn || 'Login'} • SantuOS ID</title>
</svelte:head>

<Template id={TPL_AUTH_PROVIDERS} bind:value={providers} />
<Template id={TPL_ATPROTO_ID} bind:value={atprotoId} />
<Template id={TPL_CLIENT_NAME} bind:value={clientName} />
<Template id={TPL_CLIENT_URL} bind:value={clientUri} />
<Template id={TPL_CLIENT_FAVICON_UPDATED} {clientId} bind:value={clientFaviconUpdated} />
<Template id={TPL_CSRF_TOKEN} bind:value={csrfToken} />
<Template id={TPL_LOGIN_ACTION} bind:value={loginAction} />
<Template id={TPL_IS_REG_OPEN} bind:value={isRegOpen} />
<Template id={TPL_PASSKEY_REG_TYPE} bind:value={passkeyRegType} />

{#snippet error()}
    {#if err}
        <div class="santu-err" role="alert">
            <div>
                {err}
                {#if err === passkeyDiscoverErr}
                    <br />{s.passkeyMissing}
                {/if}
            </div>
        </div>
    {/if}
{/snippet}

{#if isAutoRefreshing}
    <div class="loadingGlobal">
        <Loading global />
    </div>
{/if}

<SantuPage title={emailSuccess ? s.mailTitle : showReset ? s.resetTitle : s.signIn}>
    {#if mfaPurpose}
        <!--
        TODO we could pass in an optional loginCodeExp and make sure
        it fits inside the exp returned inside the WebauthnRequest later on
        to output proper logs in case of misconfiguration.
        Another approach would be to check this in the backend and emit warning logs.
        -->
        {#if mfaKind == 'webauthn'}
            <WebauthnRequest purpose={mfaPurpose} onSuccess={onMfaSuccess} onError={onMfaError} />
        {:else if mfaKind == 'otp' && activeOtps}
            <OtpRequest
                {activeOtps}
                purpose={mfaPurpose}
                onSuccess={onMfaSuccess}
                onError={onMfaError}
            />
        {/if}
    {/if}

    {#if emailSuccess}
        <p class="santu-lead" role="status">{s.resetSent} <b>{email}</b></p>
        <p class="santu-hint">{s.spam}</p>
        <Button level={2} onclick={handleHideReset}>{s.toSignIn}</Button>
    {:else}
        {#if showReset}
            <p class="santu-lead">{s.resetLead}</p>
        {:else if clientId !== 'rauthy' && clientName}
            <!-- the mockup only covers SantuOS ID itself, but other apps must stay recognizable -->
            <p class="santu-lead">
                {s.client}
                {#if clientUriNormalized}
                    <a href={clientUriNormalized}>{clientName}</a>
                {:else}
                    <b>{clientName}</b>
                {/if}
            </p>
        {/if}

        {#if clientMfaForce}
            {@render error()}
            <Button onclick={() => (window.location.href = '/auth/v1/account')}>
                {s.toAccount}
            </Button>
        {:else}
            <Form action={authorizeUrl} onSubmit={showReset ? requestReset : onSubmit}>
                {#if isAtproto}
                    <Input
                        bind:ref={refLogin}
                        name="handle"
                        bind:value={atprotoHandle}
                        label="Handle / DID"
                        placeholder="Handle / DID"
                        pattern={PATTERN_ATPROTO_ID}
                        disabled={tooManyRequests}
                        width={inputWidth}
                        required
                    />
                {:else}
                    <Input
                        bind:ref={refLogin}
                        typ="email"
                        name="email"
                        bind:value={email}
                        autocomplete="email"
                        label={s.email}
                        placeholder={s.email}
                        errMsg={s.emailInvalid}
                        disabled={tooManyRequests || clientMfaForce || isLoading}
                        onInput={onEmailInput}
                        width={inputWidth}
                        required
                    />
                {/if}

                {#if showPasswordInput}
                    <InputPassword
                        bind:ref={refPassword}
                        name="password"
                        bind:value={password}
                        autocomplete="current-password"
                        label={s.password}
                        placeholder={s.password}
                        maxLength={256}
                        disabled={tooManyRequests || clientMfaForce || isLoading}
                        width={inputWidth}
                        required
                    />
                {:else}
                    <!-- This only exists to help password managers to trigger an auto-fill  -->
                    <input type="password" hidden aria-hidden="true" style:display="none" />
                {/if}

                {@render error()}

                {#if !tooManyRequests}
                    <div class="santu-actions">
                        {#if showReset && !isAtproto}
                            <Button type="submit" {isLoading}>{s.sendLink}</Button>
                            <Button level={3} onclick={handleHideReset}>{s.toSignIn}</Button>
                        {:else}
                            <Button
                                type="submit"
                                onclick={ev => {
                                    if (isLoginEmpty()) {
                                        ev.preventDefault();
                                    } else {
                                        onSubmit();
                                    }
                                }}
                                {isLoading}
                            >
                                {s.signIn}
                            </Button>
                            {#if isAtproto}
                                <Button level={3} onclick={toggleAtproto}>{s.cancel}</Button>
                            {:else}
                                <Button level={3} onclick={handleShowReset}>{s.forgot}</Button>
                            {/if}
                        {/if}
                    </div>
                {/if}
            </Form>

            {#if !showReset && !isAtproto}
                <div class="santu-actions santu-quiet">
                    {#if isRegOpen && !tooManyRequests}
                        <a
                            class="santu-link"
                            href={clientUri
                                ? `/auth/v1/users/register?redirect_uri=${clientUri}`
                                : '/auth/v1/users/register'}
                            target="_blank"
                        >
                            {s.signUp}
                        </a>
                    {/if}
                    {#if isPasskeyDiscoverable}
                        <Button level={3} onclick={onPasskeyDiscover} isDisabled={isLoading}>
                            {s.passkey}
                        </Button>
                    {/if}
                </div>

                {#if providers.length > 0}
                    <div class="santu-field">
                        <p class="santu-hint">{s.or}</p>
                        <div class="santu-actions">
                            {#each providers as provider (provider.id)}
                                <ButtonAuthProvider
                                    ariaLabel={`Login: ${provider.name}`}
                                    {provider}
                                    onclick={isProviderAtProto(provider.id)
                                        ? toggleAtproto
                                        : providerLogin}
                                    {isLoading}
                                />
                            {/each}
                        </div>
                    </div>
                {/if}
            {/if}
        {/if}
    {/if}

    {#if tos}
        <TosAccept {tos} {tosAcceptCode} onToSAccept={handleAuthRes} {onToSCancel} />
    {/if}

    <Modal bind:showModal={showModalUpdate} strict>
        <p>{t.authorize.needsUserUpdate}</p>
        <Button onclick={() => window.location.replace('/auth/v1/account')}>
            {t.authorize.navigateToAccount}
        </Button>
    </Modal>
</SantuPage>

<style>
    .loadingGlobal {
        width: 100dvw;
        height: 100dvh;
        position: absolute;
        background-color: hsla(var(--bg) / 0.85);
        z-index: 99;
    }
</style>
