<script lang="ts">
    import { untrack } from 'svelte';
    import { useI18n } from '$state/i18n.svelte.js';
    import { fetchGet } from '$api/fetch';
    import type { DeviceResponse } from '$api/types/device.ts';
    import Device from './Device.svelte';
    import { useSantu } from '$lib5/santuText';
    import { expectedNewDevice, forgetNewDevice, POLL_MS } from './newDevice';

    let {
        userId,
    }: {
        userId: string;
    } = $props();

    let t = useI18n();
    let s = useSantu();

    let devices: DeviceResponse[] = $state([]);
    // `connecting` while we wait for a device just allowed, `late` if it did not show up in time
    let newDevice: undefined | 'connecting' | 'late' = $state();

    $effect(() => {
        const id = userId;
        return untrack(() => showDevices(id));
    });

    // Fetches the list once, or every few seconds while a new device is expected. Returns the cleanup.
    function showDevices(id: string) {
        let expected = expectedNewDevice(id);
        let poll: undefined | number;
        let deadline: undefined | number;
        let left = false;

        devices = [];
        newDevice = undefined;
        if (expected) {
            deadline = window.setTimeout(() => stopWaiting('late'), expected.until - Date.now());
        }

        function stopWaiting(result: undefined | 'late') {
            expected = undefined;
            clearTimeout(poll);
            clearTimeout(deadline);
            forgetNewDevice();
            newDevice = result;
        }

        async function fetchDevices() {
            let res = await fetchGet<DeviceResponse[]>(`/auth/v1/users/${id}/devices`);
            if (left) {
                return;
            }
            if (res.body) {
                // only adds: an answer asked for before a rename or a disconnect must not undo it
                devices.push(...res.body.filter(d => !devices.some(known => known.id === d.id)));
            } else {
                console.error('error fetching devices: ' + res.error);
            }

            if (!expected) {
                return;
            }
            const known = expected.known;
            if (res.body?.some(d => !known.includes(d.id))) {
                stopWaiting(undefined);
            } else if (res.status === 429) {
                stopWaiting('late');
            } else {
                newDevice = 'connecting';
                poll = window.setTimeout(fetchDevices, POLL_MS);
            }
        }

        fetchDevices();

        return () => {
            left = true;
            clearTimeout(poll);
            clearTimeout(deadline);
        };
    }
</script>

<div class="head">
    {t?.account.devicesDesc || 'Devices linked to this account'}
</div>

<div class="connecting" role="status">
    {#if newDevice}
        <p>{newDevice === 'connecting' ? s.deviceConnecting : s.deviceLate}</p>
    {/if}
</div>

<div class="devices">
    {#if userId}
        {#each devices as device, i (device.id)}
            <Device bind:device={devices[i]} {userId} />
        {/each}
    {/if}
</div>

<style>
    .head {
        margin: 0.5rem 0;
    }

    .connecting p {
        margin: 0.5rem 0;
    }

    .devices {
        width: 100%;
    }
</style>
