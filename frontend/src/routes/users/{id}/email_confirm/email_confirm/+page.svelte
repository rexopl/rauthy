<script lang="ts">
    import Button from '$lib5/button/Button.svelte';
    import SantuPage from '$lib5/SantuPage.svelte';
    import { useSantu } from '$lib5/santuText';
    import Template from '$lib5/Template.svelte';
    import { TPL_EMAIL_NEW, TPL_EMAIL_OLD } from '$utils/constants.js';

    let s = useSantu();

    let emailOld = $state('old@mail.org');
    let emailNew = $state('new@mail.org');
</script>

<svelte:head>
    <title>{s?.emailChangedTitle || 'E-Mail Change Confirm'} • SantuOS ID</title>
</svelte:head>

<Template id={TPL_EMAIL_OLD} bind:value={emailOld} />
<Template id={TPL_EMAIL_NEW} bind:value={emailNew} />

<SantuPage title={s.emailChangedTitle}>
    <p class="santu-lead">{s.emailChangedLead} <b>{emailNew}</b>.</p>
    <p class="santu-hint santu-break">{s.emailBefore} {emailOld}</p>
    <Button onclick={() => window.location.replace('/auth/v1/account')}>{s.signIn}</Button>
</SantuPage>
