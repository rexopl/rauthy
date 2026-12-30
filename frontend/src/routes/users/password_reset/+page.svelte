<script lang="ts">
    import Button from '$lib/button/Button.svelte';
    import Input from '$lib/form/Input.svelte';
    import SantuPage from '$lib/SantuPage.svelte';
    import { useSantu } from '$lib/santuText';
    import { useParam } from '$state/param.svelte.js';
    import Form from '$lib/form/Form.svelte';
    import { fetchPost } from '$api/fetch';
    import { fetchSolvePow } from '$utils/pow';
    import type { RequestResetRequest } from '$api/types/authorize';

    let s = useSantu();

    let email_hint = useParam('email_hint');

    let sentTo = $state('');
    let isLoading = $state(false);
    let err = $state('');
    let success = $state(false);

    async function onSubmit(form: HTMLFormElement, params: URLSearchParams) {
        isLoading = true;
        err = '';

        let email = params.get('email');
        if (!email) {
            console.error('email is empty');
            return;
        }
        let pow = (await fetchSolvePow()) || '';
        let payload: RequestResetRequest = { email, pow };

        let res = await fetchPost(form.action, payload);
        if (res.error) {
            err = res.error.message;
        } else {
            sentTo = email;
            success = true;
        }

        isLoading = false;
    }
</script>

<svelte:head>
    <title>{s?.resetTitle || 'Password'} • SantuOS ID</title>
</svelte:head>

<SantuPage title={success ? s.mailTitle : s.resetTitle}>
    {#if success}
        <p class="santu-lead" role="status">{s.resetSent} <b>{sentTo}</b></p>
        <p class="santu-hint">{s.spam}</p>
        <Button level={2} onclick={() => (success = false)}>{s.changeAddress}</Button>
    {:else}
        <p class="santu-lead">{s.resetLead}</p>

        <Form action="/auth/v1/users/request_reset" {onSubmit} withPowAs="pow">
            <Input
                typ="email"
                name="email"
                autocomplete="email"
                label={s.email}
                placeholder={s.email}
                errMsg={s.emailInvalid}
                width="var(--santu-l)"
                required
                value={sentTo || email_hint.get()}
            />

            {#if err}
                <div class="santu-err" role="alert">{err}</div>
            {/if}

            <div class="santu-actions">
                <Button type="submit" {isLoading}>{s.sendLink}</Button>
                <a class="santu-link" href="/auth/v1/account">{s.toSignIn}</a>
            </div>
        </Form>
    {/if}
</SantuPage>
