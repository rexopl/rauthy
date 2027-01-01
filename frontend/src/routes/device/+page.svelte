<script lang="ts">
    import { onMount } from 'svelte';
    import { redirectToLogin } from '$utils/helpers';
    import Input from '$lib5/form/Input.svelte';
    import Button from '$lib5/button/Button.svelte';
    import { TPL_DEVICE_USER_CODE_LENGTH } from '$utils/constants';
    import { fetchSolvePow } from '$utils/pow';
    import Form from '$lib5/form/Form.svelte';
    import SantuPage from '$lib5/SantuPage.svelte';
    import { loadError, useSantu } from '$lib5/santuText';
    import Template from '$lib5/Template.svelte';
    import { useParam } from '$state/param.svelte';
    import type { SessionResponse } from '$api/types/session.ts';
    import { fetchGet, fetchPost } from '$api/fetch';
    import { PATTERN_ALNUM } from '$utils/patterns';
    import type {
        DeviceResponse,
        DeviceVerifyRequest,
        DeviceVerifyResponse,
    } from '$api/types/device.ts';
    import { expectNewDevice } from '$lib5/devices/newDevice';

    let s = useSantu();
    let session: undefined | SessionResponse = $state();

    let err = $state('');
    let errDetails = $state('');
    let isError = $state(false);
    let isLoading = $state(false);
    let userCodeLength = $state(8);

    let scopes: undefined | string[] = $state();
    let isAccepted = $state(false);
    let isDeclined = $state(false);

    let userCode = $state('');

    onMount(loadSession);

    async function loadSession() {
        let param = useParam('code');
        let code = param.get() || '';
        userCode = code;

        isLoading = true;
        let res = await fetchGet<SessionResponse>('/auth/v1/oidc/sessioninfo');
        isLoading = false;
        if (res.status === 429 || res.status >= 500 || !res.status) {
            // says nothing about the session, and the login page would not work either
            err = loadError(res);
        } else if (res.body) {
            err = '';
            if (res.body.state != 'Auth') {
                redirectToLogin(`device?code=${code}`);
            }
            session = res.body;
        } else if (code) {
            redirectToLogin(`device?code=${code}`);
        } else {
            redirectToLogin('device');
        }
    }

    async function onSubmit(deviceAccepted: 'accept' | 'decline' | 'pending') {
        err = '';
        errDetails = '';

        if (isError) {
            return;
        }
        if (userCode.length < userCodeLength) {
            err = s.deviceCodeLength(userCodeLength);
            return;
        }
        if (userCode.length > userCodeLength) {
            err = s.deviceCodeLength(userCodeLength);
            return;
        }
        isLoading = true;

        let tooMany: undefined | string;
        let pow = await fetchSolvePow(res => {
            if (res.status === 429 || !res.status) {
                tooMany = res.error?.message;
            }
        });
        if (!pow) {
            err = tooMany || s.genericError;
            isLoading = false;
            return;
        }
        // The list opened afterwards waits for a device which is not on it now. Ask before allowing,
        // the device cannot be there earlier.
        let userId = session?.user_id;
        let known: undefined | string[];
        if (deviceAccepted === 'accept' && userId) {
            let list = await fetchGet<DeviceResponse[]>(
                `/auth/v1/users/${userId}/devices`,
                'json',
                'noRedirect',
            );
            known = list.body?.map(d => d.id);
        }
        let payload: DeviceVerifyRequest = {
            user_code: userCode,
            pow,
            device_accepted: deviceAccepted,
        };
        let res = await fetchPost<DeviceVerifyResponse>('/auth/v1/oidc/device/verify', payload);
        if (res.status === 200 && res.body) {
            scopes = res.body.scopes?.split(' ') || ['openid'];
        } else if (res.status === 202) {
            isAccepted = true;
            if (userId && known) {
                expectNewDevice(userId, known);
            }
            setTimeout(() => {
                window.location.replace('/auth/v1/account?v=devices');
            }, 2000);
        } else if (res.status === 204) {
            isDeclined = true;
        } else if (
            // a 404 page of a proxy says nothing about the code
            (res.status === 404 && res.error?.error !== 'HTTP 404') ||
            res.error?.message === 'DeviceAuthCode does not exist'
        ) {
            err = s.deviceWrongCode;
        } else if (res.status === 429 || !res.status) {
            err = res.error?.message || '';
        } else {
            console.error(res);
            err = s.genericError;
            errDetails = res.error?.message || '';
        }

        isLoading = false;
    }
</script>

<svelte:head>
    <title>{s?.deviceTitle || 'Device Authorization'} • SantuOS ID</title>
</svelte:head>

<Template id={TPL_DEVICE_USER_CODE_LENGTH} bind:value={userCodeLength} />

{#snippet error()}
    {#if err}
        <div class="santu-err" role="alert">{err}</div>
        {#if errDetails}
            <details>
                <summary>{s.details}</summary>
                <p class="santu-hint santu-break">{errDetails}</p>
            </details>
        {/if}
    {/if}
{/snippet}

<SantuPage
    title={isAccepted
        ? s.deviceOkTitle
        : isDeclined
          ? s.deviceNoTitle
          : scopes
            ? s.deviceAskTitle
            : s.deviceTitle}
>
    {#if session}
        {#if scopes === undefined}
            <p class="santu-lead">{s.deviceLead}</p>

            <Form action="" onSubmit={() => onSubmit('pending')}>
                <Input
                    name="userCode"
                    autocomplete="off"
                    label={s.deviceCode}
                    placeholder={s.deviceCode}
                    errMsg={s.deviceCodeLength(userCodeLength)}
                    width="var(--santu-m)"
                    bind:value={userCode}
                    bind:isError
                    required
                    min={userCodeLength.toString()}
                    max={userCodeLength.toString()}
                    pattern={PATTERN_ALNUM}
                />

                {@render error()}

                <Button type="submit" {isLoading}>{s.next}</Button>
            </Form>
        {:else if isAccepted}
            <p class="santu-lead" role="status">{s.deviceOkLead}</p>
        {:else if isDeclined}
            <p class="santu-lead" role="status">{s.deviceNoLead}</p>
        {:else}
            <p class="santu-lead">{s.deviceAskLead} <b>{userCode}</b>:</p>
            <ul class="santu-list">
                {#each scopes as scope}
                    <li>{s.scopes[scope] ?? scope}</li>
                {/each}
            </ul>
            <p class="santu-hint">{s.deviceAskHint}</p>

            {@render error()}

            <div class="santu-actions">
                <Button onclick={() => onSubmit('accept')} {isLoading}>{s.allow}</Button>
                <Button level={2} onclick={() => onSubmit('decline')} {isLoading}>{s.deny}</Button>
            </div>
        {/if}
    {:else if err}
        {@render error()}
        <Button onclick={loadSession} {isLoading}>{s.retry}</Button>
    {/if}
</SantuPage>
