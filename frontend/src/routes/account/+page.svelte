<script lang="ts">
    import AccMain from '$lib5/account/AccMain.svelte';
    import { redirectToLogin } from '$utils/helpers';
    import Main from '$lib5/Main.svelte';
    import ContentCenter from '$lib5/ContentCenter.svelte';
    import { useI18n } from '$state/i18n.svelte';
    import { type UserResponse } from '$api/types/user';
    import { fetchGet } from '$api/fetch';
    import type { WebIdResponse } from '$api/types/web_id.ts';
    import { useSession } from '$state/session.svelte';
    import SantuPage from '$lib5/SantuPage.svelte';
    import Button from '$lib5/button/Button.svelte';
    import { loadError, useSantu } from '$lib5/santuText';
    import type { SessionInfoResponse } from '$api/types/session.ts';

    let t = useI18n();
    let s = useSantu();
    let session = useSession('account');

    let user: undefined | UserResponse = $state();
    let webIdData: undefined | WebIdResponse = $state();
    let isReady = $state(false);
    let err = $state('');
    let isLoading = $state(false);

    $effect(() => {
        let info = session.get();
        if (info) {
            fetchInfo(info);
        }
    });

    async function fetchInfo(s: SessionInfoResponse) {
        const userId = s.user_id;
        if (userId) {
            isLoading = true;
            let res = await Promise.all([
                fetchGet<UserResponse>(`/auth/v1/users/${userId}`),
                fetchGet<WebIdResponse>(`/auth/v1/users/${userId}/webid/data`),
            ]);
            isLoading = false;

            const status = res[0].status;
            if (res[0].body) {
                user = res[0].body;
                err = '';
            } else if (status >= 400 && status < 500 && status !== 429) {
                redirectToLogin('account');
            } else {
                // says nothing about the session, and the login page would not work either
                err = loadError(res[0]);
                return;
            }

            if (res[1].body) {
                webIdData = res[1].body;
            } else if (res[1].status === 404) {
                webIdData = {
                    user_id: userId,
                    expose_email: false,
                };
            } else {
                // now it can only be a 405 -> webid is not enabled -> do nothing
            }

            isReady = true;
        } else {
            console.error('no user_id in session');
        }
    }

    function retry() {
        const info = session.get();
        if (info) {
            fetchInfo(info);
        } else {
            session.retry();
        }
    }
</script>

<svelte:head>
    <!--
    for some reason, t can be undefined in the svelte:head section even though it never is
    inside the component, even during init and before the very first render
    -->
    <title>{t?.account.account || 'Account'} {user?.email}</title>
</svelte:head>

{#if err || session.error()}
    <SantuPage title={t.account.account}>
        <div class="santu-err" role="alert">{err || session.error()}</div>
        <Button onclick={retry} isLoading={isLoading || session.isRetrying()}>{s.retry}</Button>
    </SantuPage>
{:else}
    <Main>
        <ContentCenter>
            {#if isReady && session && user}
                <AccMain bind:user bind:webIdData />
            {/if}
        </ContentCenter>
    </Main>
{/if}
