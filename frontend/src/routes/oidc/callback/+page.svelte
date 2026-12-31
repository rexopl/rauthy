<script lang="ts">
    import {
        deleteVerifierFromStorage,
        getVerifierFromStorage,
        redirectToLogin,
        saveCsrfToken,
    } from '$utils/helpers.js';
    import { onMount } from 'svelte';
    import {
        CLIENT_ID,
        REDIRECT_URI_SUCCESS,
        REDIRECT_URI_SUCCESS_ACC,
        TPL_STATUS_CODE,
    } from '$utils/constants.js';
    import { useParam } from '$state/param.svelte';
    import { handleResponse, type IResponse, send } from '$api/fetch';
    import type { SessionInfoResponse } from '$api/types/session';
    import Button from '$lib5/button/Button.svelte';
    import SantuPage from '$lib5/SantuPage.svelte';
    import { loadError, useSantu } from '$lib5/santuText';

    let s = useSantu();
    let err = $state('');
    let isLoading = $state(false);
    // Only set after the code has been exchanged. From there on, trying again is harmless.
    let accessToken = $state('');

    let pCode = useParam('code');
    let pState = useParam('state');

    onMount(async () => {
        // The server only adds a status if there is no session. The code belongs to another one then,
        // and must not be sent.
        if (document.getElementById(TPL_STATUS_CODE)) {
            err = s.errorLead;
            return;
        }

        let code = pCode.get();
        if (!code) {
            console.error('no `code` given');
            err = s.errorLead;
            return;
        }

        const data = new URLSearchParams();
        data.append('grant_type', 'authorization_code');
        data.append('code', code);
        data.append('redirect_uri', `${window.location.origin}/auth/v1/oidc/callback`);
        data.append('client_id', CLIENT_ID);
        data.append('code_verifier', getVerifierFromStorage());

        // get and save the tokens
        let res = await handleResponse<{ access_token?: string }>(
            await send('/auth/v1/oidc/token', {
                method: 'POST',
                headers: {
                    'Content-type': 'application/x-www-form-urlencoded',
                    Accept: 'application/json',
                },
                body: data,
            }),
            'noRedirect',
        );
        if (res.body?.access_token) {
            accessToken = res.body.access_token;
            await finish();
        } else {
            // The code works only once, and after an error it is unknown if it has been used already.
            // It must never be sent again, only a new login helps.
            fail(res);
        }
    });

    async function finish() {
        // // Save the access token in case we need to fetch a fresh CSRF token
        // saveAccessToken(body.access_token);
        // // ID Token is saved for the automatic logout with 'token_hint'
        // if (body.id_token) {
        //     saveIdToken(body.id_token);
        // }

        isLoading = true;
        let res = await handleResponse<SessionInfoResponse>(
            await send('/auth/v1/oidc/sessioninfo/xsrf', {
                method: 'GET',
                headers: {
                    'Content-Type': 'application/json',
                    Accept: 'application/json',
                    Authorization: `Bearer ${accessToken}`,
                },
            }),
            'noRedirect',
        );
        isLoading = false;

        if (!res.body?.csrf_token) {
            if (isRefused(res)) {
                accessToken = '';
            }
            fail(res);
            return;
        }
        err = '';
        saveCsrfToken(res.body.csrf_token);
        deleteVerifierFromStorage();

        let redirectTo = window.location.origin + REDIRECT_URI_SUCCESS;
        let state = pState.get();
        if (state) {
            if (state === 'account') {
                redirectTo = window.location.origin + REDIRECT_URI_SUCCESS_ACC;
            } else if (state.startsWith('device')) {
                redirectTo = `${window.location.origin}/auth/v1/${state}`;
            }
        }
        window.location.replace(redirectTo);
    }

    // The server has understood the request and said no, asking again would not change it.
    function isRefused(res: IResponse<unknown>): boolean {
        return res.status >= 400 && res.status < 500 && res.status !== 429;
    }

    function fail(res: IResponse<unknown>) {
        console.error(res.status, res.error);
        err = isRefused(res) ? s.errorLead : loadError(res);
    }

    // Not a link to the account: the session may exist already, but without its CSRF token here.
    function login() {
        const state = pState.get();
        if (state === 'admin') {
            redirectToLogin(state);
        } else if (state?.startsWith('device')) {
            redirectToLogin(encodeURIComponent(state));
        } else {
            redirectToLogin('account');
        }
    }
</script>

<svelte:head>
    <title>{s?.signIn || 'Callback'} • SantuOS ID</title>
</svelte:head>

<SantuPage title={err ? s.signInFailed : s.signingIn}>
    {#if err}
        <div class="santu-err" role="alert">{err}</div>
        {#if accessToken}
            <Button onclick={finish} {isLoading}>{s.retry}</Button>
        {:else}
            <Button onclick={login}>{s.toSignIn}</Button>
        {/if}
    {/if}
</SantuPage>
