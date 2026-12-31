<script lang="ts">
    import { getCsrfToken, purgeStorage, saveCsrfToken } from '$utils/helpers';
    import Button from '$lib5/button/Button.svelte';
    import SantuPage from '$lib5/SantuPage.svelte';
    import { useSantu } from '$lib5/santuText';
    import type { LogoutParams } from '$api/types/logout.ts';
    import Template from '$lib5/Template.svelte';
    import { IS_DEV, TPL_CSRF_TOKEN } from '$utils/constants';
    import { useParam } from '$state/param.svelte';
    import { errorFromResponse, formDataFromObj, send } from '$api/fetch';

    let s = useSantu();
    let isLoading = $state(false);
    let isLoggedOut = $state(false);
    let err = $state('');

    let csrfToken = $state('');
    let logoutData: LogoutParams = $state({
        post_logout_redirect_uri: useParam('post_logout_redirect_uri').get(),
        id_token_hint: useParam('id_token_hint').get(),
        state: useParam('state').get(),
    });

    $effect(() => {
        if (csrfToken) {
            saveCsrfToken(csrfToken);
        }
    });

    $effect(() => {
        if (logoutData.id_token_hint) {
            handleLogout();
        }
    });

    function handleCancel() {
        window.location.replace('/auth/v1/');
    }

    // the server only redirects to `post_logout_redirect_uri` together with an `id_token_hint`
    function isForeignTarget(): boolean {
        const { id_token_hint, post_logout_redirect_uri: uri } = logoutData;
        const origin = window.location.origin;
        return !!id_token_hint && !!uri && new URL(uri, origin).origin !== origin;
    }

    async function handleLogout() {
        isLoading = true;
        err = '';
        let csrfToken = getCsrfToken();

        let url = '/auth/v1/oidc/logout';
        if (IS_DEV) {
            url = '/auth/v1/dev/logout';
        }

        const res = await send(url, {
            method: 'POST',
            headers: {
                'Content-type': 'application/x-www-form-urlencoded',
                'x-csrf-token': csrfToken,
            },
            // Never followed: `fetch` is not allowed to read the page of another app, and would
            // report a failure although the logout went through.
            redirect: 'manual',
            body: formDataFromObj(logoutData),
        });

        if (!res.ok && res.type !== 'opaqueredirect') {
            // probably still logged in, the token is kept for another try
            err = res.status >= 500 ? s.errorServer : s.sessionGone;
            if (!res.status || res.status === 429) err = (await errorFromResponse(res)).message;
            isLoading = false;
            return;
        }
        purgeStorage();

        // The script cannot see where the server redirects to, and `post_logout_redirect_uri` is
        // only a parameter of this page. It must not be opened from here, so another app ends here.
        if (isForeignTarget()) {
            isLoggedOut = true;
        } else {
            handleCancel();
        }
    }
</script>

<svelte:head>
    <title>{s?.logout || 'Logout'} • SantuOS ID</title>
</svelte:head>

<Template id={TPL_CSRF_TOKEN} bind:value={csrfToken} />

{#if isLoggedOut}
    <SantuPage title={s.loggedOutTitle}>
        <p class="santu-lead">{s.loggedOutLead}</p>

        <div class="santu-actions">
            <Button onclick={handleCancel}>{s.toStart}</Button>
        </div>
    </SantuPage>
{:else}
    <SantuPage title={s.logoutTitle}>
        <p class="santu-lead">{s.logoutLead}</p>

        {#if err}
            <div class="santu-err" role="alert">{err}</div>
        {/if}

        <div class="santu-actions">
            <Button onclick={handleLogout} {isLoading}>{s.logout}</Button>
            <Button level={3} onclick={handleCancel}>{s.cancel}</Button>
        </div>
    </SantuPage>
{/if}
