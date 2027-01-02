<script lang="ts">
    import type { DeviceRequest, DeviceResponse } from '$api/types/device.ts';
    import { formatDateFromTs } from '$utils/helpers';
    import IconStop from '$icons/IconStop.svelte';
    import Input from '$lib5/form/Input.svelte';
    import { useI18n } from '$state/i18n.svelte';
    import { untrack } from 'svelte';
    import Expandable from '$lib5/Expandable.svelte';
    import { PATTERN_CLIENT_NAME } from '$utils/patterns';
    import LabeledValue from '$lib5/LabeledValue.svelte';
    import Button from '$lib5/button/Button.svelte';
    import { fetchDelete, fetchPut } from '$api/fetch';
    import { useSantu } from '$lib5/santuText';

    let {
        device = $bindable(),
        userId,
    }: {
        device: DeviceResponse;
        userId: string;
    } = $props();

    let t = useI18n();
    let s = useSantu();

    // No renewal and no access left. A device of an app without refresh tokens never has a renewal,
    // but keeps its access until it expires.
    let disconnected = $derived(!device.refresh_exp && device.access_exp <= Date.now() / 1000);

    // Older devices got their id as the name.
    let shownName = $derived(
        device.name === device.id ? s.deviceUnnamed(device.created) : device.name,
    );
    let name = $state(untrack(() => shownName));

    async function onSaveName() {
        let payload: DeviceRequest = {
            device_id: device.id,
            name,
        };
        let res = await fetchPut(`/auth/v1/users/${userId}/devices`, payload);
        if (!res.error) {
            // update the name in memory to blend out the save button
            device.name = name;
        } else {
            console.error(res.error);
        }
    }

    async function onRevokeRefresh() {
        let payload: DeviceRequest = {
            device_id: device.id,
        };
        let res = await fetchDelete(`/auth/v1/users/${userId}/devices`, payload);
        if (!res.error) {
            device.access_exp = Math.floor(Date.now() / 1000);
            device.refresh_exp = undefined;
        } else {
            console.error(res.error);
        }
    }
</script>

<Expandable>
    {#snippet summary()}
        <div class="device-header">
            <div class="device-head font-mono">
                {shownName}
            </div>
            {#if disconnected}
                <div class="device-state font-label">{s.deviceDisconnected}</div>
            {/if}
        </div>
    {/snippet}

    {#snippet details()}
        <div class="device">
            <LabeledValue label={t.account.deviceId} mono>
                {device.id}
            </LabeledValue>

            <div class="row">
                <Input
                    bind:value={name}
                    autocomplete="off"
                    width="17rem"
                    label={t.account.deviceName}
                    placeholder={t.account.deviceName}
                    onEnter={onSaveName}
                    pattern={PATTERN_CLIENT_NAME}
                    required
                />
                {#if name !== shownName}
                    <div class="saveButton">
                        <Button onclick={onSaveName}>
                            {t.common.save}
                        </Button>
                    </div>
                {/if}
            </div>

            <LabeledValue label={t.account.regDate}>
                {formatDateFromTs(device.created)}
            </LabeledValue>

            {#if disconnected}
                <LabeledValue label={s.deviceState}>
                    {s.deviceDisconnected}
                </LabeledValue>
            {:else}
                <LabeledValue label={t.account.accessExp}>
                    {formatDateFromTs(device.access_exp)}
                </LabeledValue>
            {/if}

            {#if device.refresh_exp}
                <LabeledValue label={t.account.accessRenew}>
                    <div>
                        {formatDateFromTs(device.refresh_exp)}
                    </div>
                    {#snippet button()}
                        <Button ariaLabel={t.common.delete} invisible onclick={onRevokeRefresh}>
                            <div title={t.common.delete}>
                                <IconStop />
                            </div>
                        </Button>
                    {/snippet}
                </LabeledValue>
            {/if}

            <LabeledValue label={t.account.regIp}>
                {device.peer_ip}
            </LabeledValue>
        </div>
    {/snippet}
</Expandable>

<style>
    .device {
        margin: 0 0.5rem;
    }

    .device-header {
        display: flex;
        align-items: center;
        flex-wrap: wrap;
    }

    .device-state {
        margin: 3px 10px;
        color: hsla(var(--text) / 0.9);
    }

    .device-head {
        display: flex;
        align-items: center;
        margin: 3px 10px;
    }

    .row {
        display: flex;
        gap: 0.66rem;
        flex-wrap: wrap;
    }

    .saveButton {
        margin-top: 0.5rem;
    }
</style>
