<script lang="ts">
    import { getCsrfToken, purgeStorage, saveCsrfToken } from '$utils/helpers';
    import Button from '$lib5/button/Button.svelte';
    import SantuPage from '$lib5/SantuPage.svelte';
    import { useSantu } from '$lib5/santuText';
    import type { LogoutParams } from '$api/types/logout.ts';
    import Template from '$lib5/Template.svelte';
    import { IS_DEV, TPL_CSRF_TOKEN } from '$utils/constants';
    import { useParam } from '$state/param.svelte';
    import { formDataFromObj } from '$api/fetch';

    let s = useSantu();
    let isLoading = $state(false);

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

    async function handleLogout() {
        isLoading = true;
        let csrfToken = getCsrfToken();
        purgeStorage();

        let url = '/auth/v1/oidc/logout';
        if (IS_DEV) {
            url = '/auth/v1/dev/logout';
        }

        await fetch(url, {
            method: 'POST',
            headers: {
                'Content-type': 'application/x-www-form-urlencoded',
                'x-csrf-token': csrfToken,
            },
            // manual necessary during dev to avoid CORS issues when using the DEV vs static UI
            redirect: IS_DEV ? 'manual' : 'follow',
            body: formDataFromObj(logoutData),
        });

        // the fetch should always return a 302 and redirect automatically on success
        handleCancel();
    }
</script>

<svelte:head>
    <title>{s?.logout || 'Logout'} • SantuOS ID</title>
</svelte:head>

<Template id={TPL_CSRF_TOKEN} bind:value={csrfToken} />

<SantuPage title={s.logoutTitle}>
    <p class="santu-lead">{s.logoutLead}</p>

    <div class="santu-actions">
        <Button onclick={handleLogout} {isLoading}>{s.logout}</Button>
        <Button level={3} onclick={handleCancel}>{s.cancel}</Button>
    </div>
</SantuPage>
