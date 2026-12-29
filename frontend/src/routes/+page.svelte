<script lang="ts">
    import SantuPage from '$lib5/SantuPage.svelte';
    import { useSantu } from '$lib5/santuText';
    import Template from '$lib5/Template.svelte';
    import { TPL_ADMIN_BUTTON_HIDE, TPL_IS_REG_OPEN } from '$utils/constants';

    let s = useSantu();
    let hideAdminButton = $state(true);
    let isRegOpen = $state(false);
</script>

<svelte:head>
    <title>SantuOS ID</title>
</svelte:head>

<Template id={TPL_ADMIN_BUTTON_HIDE} bind:value={hideAdminButton} />
<Template id={TPL_IS_REG_OPEN} bind:value={isRegOpen} />

<SantuPage title={s.startTitle}>
    <div class="santu-actions">
        <a class="santu-btn" href="/auth/v1/account">{s.signIn}</a>
        {#if isRegOpen}
            <a class="santu-link" href="/auth/v1/users/register">{s.signUp}</a>
        {/if}
    </div>

    {#if !hideAdminButton}
        <a class="santu-link" href="/auth/v1/admin">{s.admin}</a>
    {/if}
</SantuPage>
