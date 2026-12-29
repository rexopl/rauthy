<script lang="ts">
    import SantuPage from '$lib5/SantuPage.svelte';
    import { useSantu } from '$lib5/santuText';

    let s = useSantu();
</script>

<svelte:head>
    <title>{s?.revokedTitle || 'Login Revoke'} • SantuOS ID</title>
</svelte:head>

<SantuPage title={s.revokedTitle}>
    <p class="santu-lead">{s.revokedLead}</p>
    <p>{s.revokedPassword}</p>
    <p>{s.revokedDevices}</p>
    <a class="santu-btn" href="/auth/v1/account">{s.revokedButton}</a>
</SantuPage>
