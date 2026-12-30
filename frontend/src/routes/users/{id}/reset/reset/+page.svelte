<script lang="ts">
    import { generatePassword, normalizeClientUri } from '$utils/helpers';
    import Button from '$lib5/button/Button.svelte';
    import PasswordPolicy from '$lib5/PasswordPolicy.svelte';
    import Input from '$lib5/form/Input.svelte';
    import WebauthnRequest from '$lib5/WebauthnRequest.svelte';
    import { IS_DEV, TPL_PASSWORD_RESET } from '$utils/constants';
    import { useI18n } from '$state/i18n.svelte';
    import SantuPage from '$lib5/SantuPage.svelte';
    import { isTooManyMessage } from '$lib5/santuErrors';
    import { errorFromResponse, send } from '$api/fetch';
    import { policyHint, useSantu } from '$lib5/santuText';
    import type { PasswordResetTemplate } from '$api/templates/PasswordReset';
    import Template from '$lib5/Template.svelte';
    import { useParam } from '$state/param.svelte';
    import type { WebauthnAdditionalData } from '$mfa/webauthn/types.ts';
    import InputPassword from '$lib5/form/InputPassword.svelte';
    import A from '$lib5/A.svelte';
    import { webauthnReg } from '$mfa/webauthn/registration';
    import Form from '$lib5/form/Form.svelte';
    import { PATTERN_USER_NAME } from '$utils/patterns';
    import type { PasswordResetRequest } from '$api/types/password_reset.ts';
    import type { MfaPurpose } from '$api/types/mfa';
    import PasskeyTypeSelect from '$lib/PasskeyTypeSelect.svelte';

    const inputWidth = 'var(--santu-l)';

    let t = useI18n();
    let s = useSantu();

    let tplData: undefined | PasswordResetTemplate = $state();

    let refPasskey: undefined | HTMLInputElement = $state();
    let refPassword: undefined | HTMLInputElement = $state();

    let isLoading = $state(false);
    let err = $state('');
    let requestType = useParam('type', 'password_reset');
    // the password form is the default, a new account can switch to a Passkey instead
    let accountTypeNew = $state('password');
    let isNewUser = $derived(requestType.get()?.startsWith('new_user') || false);
    let isPasskey = $derived(isNewUser && accountTypeNew === 'passkey');
    let redirectUri = $state('');
    let success = $state(false);
    let accepted = $state(false);
    let showPolicy = $state(false);

    let mfaPurpose: undefined | MfaPurpose = $state();

    let passkeyName = $state('');
    let password = $state('');
    let passwordConfirm = $state('');

    let residentKey = $state(false);

    let reportValidityNew: undefined | (() => void) = $state();
    let reportValidityConfirm: undefined | (() => void) = $state();

    $effect(() => {
        if (accountTypeNew) {
            resetValues();
        }
    });

    $effect(() => {
        refPasskey?.focus();
    });

    $effect(() => {
        refPassword?.focus();
    });

    $effect(() => {
        if (success) {
            setTimeout(() => {
                if (redirectUri) {
                    window.location.replace(normalizeClientUri(redirectUri));
                } else {
                    navigateToAccount();
                }
            }, 5000);
        }
    });

    function navigateToAccount() {
        window.location.replace('/auth/v1/account');
    }

    function generate() {
        if (tplData) {
            let pwd = generatePassword(tplData.password_policy);
            password = pwd;
            passwordConfirm = pwd;

            requestAnimationFrame(() => {
                reportValidityNew?.();
                reportValidityConfirm?.();
            });
        }
    }

    async function handleRegister() {
        if (!tplData) {
            console.error('template data is undefined');
            return;
        }

        err = '';

        if (passkeyName.length < 1) {
            err = t.mfa.passkeyNameErr;
            return;
        }

        let res = await webauthnReg(
            tplData.user_id,
            passkeyName,
            t.authorize.invalidKeyUsed,
            t.authorize.requestExpired,
            tplData.magic_link_id,
            tplData.csrf_token,
            undefined,
            residentKey,
        );
        if (res.error) {
            console.log(res.error.toLowerCase());
            // Either completely missing attestation or no matching requirements.
            if (isTooManyMessage(res.error)) {
                err = res.error;
            } else if (res.error.toLowerCase().includes('missing attestation')) {
                err = t.account.passkeys.missingAttestation;
            } else {
                err = `${t.mfa.errorReg} - ${res.error}`;
            }
        } else {
            resetValues();
            success = true;
        }
    }

    async function passwordReset() {
        err = '';

        if (!accepted) {
            showPolicy = true;
            err = s.weak;
            return;
        }
        showPolicy = false;
        if (password !== passwordConfirm) {
            err = t.passwordReset.passwordNoMatch;
            return;
        }
        if (password.length > 256) {
            err = 'max 256';
            return;
        }

        if (tplData?.needs_mfa) {
            mfaPurpose = 'PasswordReset';
        } else {
            await onSubmitFinish();
        }
    }

    async function onSubmitFinish(mfaCode?: string) {
        if (!tplData) {
            return;
        }

        isLoading = true;

        const payload: PasswordResetRequest = {
            password,
            magic_link_id: tplData.magic_link_id,
            mfa_code: mfaCode,
        };
        let res = await send(`/auth/v1/users/${tplData.user_id}/reset`, {
            method: 'PUT',
            headers: {
                'content-type': 'application/json',
                'x-pwd-csrf-token': tplData?.csrf_token,
            },
            body: JSON.stringify(payload),
        });
        if (res.ok) {
            resetValues();
            redirectUri = res.headers.get('location') || '/auth/v1/account';
            success = true;
        } else {
            err = (await errorFromResponse(res)).message;
        }

        isLoading = false;
    }

    function onWebauthnError(error: string) {
        let isAttErr =
            error.includes('certification level') ||
            error.includes('key protection') ||
            error.includes('attachment hint');
        if (isAttErr) {
            console.error(error);
            err = t.account.passkeys.missingAttestation;
        } else {
            err = error;
        }
        mfaPurpose = undefined;
    }

    function onWebauthnSuccess(data?: WebauthnAdditionalData) {
        mfaPurpose = undefined;
        if (data && 'code' in data) {
            onSubmitFinish(data.code);
        } else {
            console.error('invalid webauthn response', data);
        }
    }

    function resetValues() {
        err = '';
        passkeyName = '';
        password = '';
        passwordConfirm = '';
    }
</script>

<svelte:head>
    <title>{s?.password || 'Password'} • SantuOS ID</title>
</svelte:head>

<Template id={TPL_PASSWORD_RESET} bind:value={tplData} />

{#snippet error()}
    {#if err}
        <div class="santu-err" role="alert">{err}</div>
    {/if}
{/snippet}

{#if IS_DEV}
    <div class="dev">
        <p>
            This window shows up during local dev,<br />
            only to be able to switch modes easily.<br />
        </p>
        <Button level={2} onclick={() => requestType.set('new_user')}>new_user</Button>
        <Button level={2} onclick={() => requestType.set('password_reset')}>password_reset</Button>
    </div>
{/if}

<SantuPage
    title={success
        ? isPasskey
            ? s.passkeyDone
            : s.passwordDone
        : isPasskey
          ? s.passkeyTitle
          : isNewUser
            ? s.newPasswordTitle
            : s.resetTitle}
    steps={isNewUser}
>
    {#if mfaPurpose && tplData}
        <WebauthnRequest
            purpose={mfaPurpose}
            resetUserId={tplData.user_id}
            onSuccess={onWebauthnSuccess}
            onError={onWebauthnError}
        />
    {/if}

    {#if success}
        {#if isPasskey}
            <p>{t.passwordReset.successPasskey2}</p>
        {/if}
        <p class="santu-lead" role="status">{s.movingOn}</p>
        <a
            class="santu-btn"
            href={redirectUri ? normalizeClientUri(redirectUri) : '/auth/v1/account'}
        >
            {s.signIn}
        </a>
    {:else if tplData}
        {#if isPasskey}
            <p class="santu-lead">{s.passkeyLead}</p>
            <Form action="" onSubmit={handleRegister}>
                <PasskeyTypeSelect bind:residentKey />
                <Input
                    bind:ref={refPasskey}
                    bind:value={passkeyName}
                    autocomplete="off"
                    label={t.mfa.passkeyName}
                    placeholder={t.mfa.passkeyName}
                    errMsg={t.mfa.passkeyNameErr}
                    width={inputWidth}
                    maxLength={32}
                    pattern={PATTERN_USER_NAME}
                    required
                />

                {@render error()}

                <div class="santu-actions">
                    <Button type="submit" {isLoading}>{s.savePasskey}</Button>
                    <Button level={3} onclick={() => (accountTypeNew = 'password')}>
                        {s.usePassword}
                    </Button>
                </div>
            </Form>
            <p class="santu-hint">
                {s.passkeyMore}
                <A href={t.passwordReset.fidoLink} target="_blank">FIDO Alliance</A>
            </p>
        {:else}
            <Form action="" onSubmit={passwordReset}>
                <div class="santu-field">
                    <InputPassword
                        bind:ref={refPassword}
                        bind:value={password}
                        autocomplete="new-password"
                        label={s.password}
                        placeholder={s.password}
                        maxLength={tplData.password_policy.length_max}
                        required
                        bind:reportValidity={reportValidityNew}
                        showCopy={password.length >= tplData.password_policy.length_min}
                        width={inputWidth}
                    />
                    <p class="santu-hint" hidden={showPolicy}>
                        {policyHint(tplData.password_policy)}
                    </p>
                    <!-- always mounted, because it is what validates the password -->
                    <div class="santu-policy" hidden={!showPolicy}>
                        <PasswordPolicy bind:accepted policy={tplData.password_policy} {password} />
                    </div>
                </div>

                <InputPassword
                    bind:value={passwordConfirm}
                    autocomplete="new-password"
                    label={s.repeat}
                    placeholder={s.repeat}
                    maxLength={tplData.password_policy.length_max}
                    bind:reportValidity={reportValidityConfirm}
                    required
                    width={inputWidth}
                />

                {@render error()}

                <div class="santu-actions">
                    <Button type="submit" {isLoading}>{s.savePassword}</Button>
                    <Button level={3} onclick={generate}>{s.generate}</Button>
                </div>
            </Form>

            {#if isNewUser}
                <div class="santu-quiet">
                    <Button level={3} onclick={() => (accountTypeNew = 'passkey')}>
                        {s.usePasskey}
                    </Button>
                </div>
            {/if}
        {/if}
    {/if}
</SantuPage>

<style>
    .dev {
        position: absolute;
        top: 0.5rem;
        right: 0.5rem;
        padding: 0.5rem;
        border-radius: var(--border-radius);
        background: hsl(var(--bg-high));
    }
</style>
