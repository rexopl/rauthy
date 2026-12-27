<script lang="ts">
    import Button from '$lib5/button/Button.svelte';
    import SantuPage from '$lib5/SantuPage.svelte';
    import { useSantu } from '$lib5/santuText';
    import Template from '$lib5/Template.svelte';
    import { TPL_ERROR_TEXT, TPL_STATUS_CODE } from '$utils/constants';
    import { page } from '$app/state';
    import { useParam } from '$state/param.svelte';

    let s = useSantu();
    let requestType = useParam('type');

    let statusCode = $state('');
    let errorText = $state('');

    let isServerError = $derived(statusCode.startsWith('5'));
    // The error is served under the URL of the link from the E-Mail.
    let link: undefined | 'password' | 'email' = $derived.by(() => {
        if (!statusCode || isServerError) {
            return undefined;
        }
        if (/\/users\/[^/]+\/reset\//.test(page.url.pathname)) {
            return 'password';
        }
        if (/\/users\/[^/]+\/email_confirm\//.test(page.url.pathname)) {
            return 'email';
        }
    });
    let isNewUser = $derived(requestType.get()?.startsWith('new_user') || false);
</script>

<svelte:head>
    <title>{s?.errorTitle || 'Error'} • SantuOS ID</title>
</svelte:head>

<Template id={TPL_STATUS_CODE} bind:value={statusCode} />
<Template id={TPL_ERROR_TEXT} bind:value={errorText} />

<SantuPage title={link ? s.linkTitle : s.errorTitle} steps={link === 'password' && isNewUser}>
    {#if link === 'password'}
        <p class="santu-lead">{s.linkLead}</p>
        <a class="santu-btn" href="/auth/v1/users/password_reset">{s.linkButton}</a>
    {:else if link === 'email'}
        <p class="santu-lead">{s.linkEmailLead}</p>
        <a class="santu-btn" href="/auth/v1/account">{s.toAccount}</a>
    {:else if isServerError}
        <p class="santu-lead">{s.errorServer}</p>
        <Button onclick={() => window.location.reload()}>{s.retry}</Button>
    {:else}
        <p class="santu-lead">{s.errorLead}</p>
        <a class="santu-btn" href="/auth/v1/account">{s.signIn}</a>
    {/if}

    {#if errorText}
        <details>
            <summary>{s.details}</summary>
            <p class="santu-hint">{statusCode}<br />{errorText}</p>
        </details>
    {/if}
</SantuPage>
