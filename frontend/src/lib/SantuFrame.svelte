<script lang="ts">
    import type { Snippet } from 'svelte';
    import { page } from '$app/state';
    import { useLang } from '$state/language.svelte';
    import { useSantu } from '$lib5/santuText';
    import ThemeSwitch from '$lib5/ThemeSwitch.svelte';
    import { TPL_STATUS_CODE } from '$utils/constants';
    import { isBrowser } from '$utils/helpers';

    let { children }: { children: Snippet } = $props();
    let pl = $derived(useLang() === 'pl');
    let s = $derived(useSantu());
    // An error page is served under the address that failed, which may be one of the admin pages.
    // Only that address: the frame stays mounted when the person moves on to another page.
    const errorPath =
        isBrowser() && document.getElementById(TPL_STATUS_CODE) ? page.url.pathname : undefined;
    // Do not change the administrative interface.
    let showFrame = $derived(
        page.url.pathname === errorPath || !page.url.pathname.includes('/admin'),
    );
    // The account page has its own language selector, which also updates the saved user language.
    let isAccount = $derived(page.url.pathname.endsWith('/account'));
    let site = $derived(pl ? 'https://santuos.com/' : 'https://santuos.com/en/');
    let nav = $derived([
        {
            href: pl ? 'https://santuos.com/system/' : 'https://santuos.com/en/system/',
            label: s.system,
        },
        { href: `https://search.santuos.com/?lang=${pl ? 'pl' : 'en'}`, label: s.search },
        {
            href: pl ? 'https://santuos.com/komunikator/' : 'https://santuos.com/en/messenger/',
            label: s.messenger,
        },
    ]);

    function switchLang() {
        // same cookie as in <LangSelector>
        document.cookie = `locale=${pl ? 'en' : 'pl'};Path=/;SameSite=Lax;Max-Age=157680000`;
        window.location.reload();
    }
</script>

{#if showFrame}
    <div class="santu-shell">
        <header class="santu-header">
            <div class="santu-nav">
                <nav class="santu-nav-left" aria-label={s.menu}>
                    {#each nav as item (item.href)}<a href={item.href}>{item.label}</a>{/each}
                    <a href="https://id.santuos.com/" aria-current="page">SantuOS ID</a>
                </nav>
                <a class="santu-logo" href={site} aria-label={s.home}>SantuOS</a>
                <div class="santu-nav-right">
                    {#if !isAccount}
                        <button
                            class="santu-lang santu-wide"
                            type="button"
                            lang={pl ? 'en' : 'pl'}
                            aria-label={pl ? 'English' : 'Polski'}
                            onclick={switchLang}
                        >
                            {pl ? 'EN' : 'PL'}
                        </button>
                    {/if}
                    <div class="santu-theme santu-wide"><ThemeSwitch /></div>
                    <details class="santu-menu">
                        <summary aria-label={s.menu}><span></span><span></span></summary>
                        <div class="santu-menu-links">
                            {#each nav as item (item.href)}<a href={item.href}>{item.label}</a
                                >{/each}
                            <div class="santu-menu-tools">
                                {#if !isAccount}
                                    <button
                                        class="santu-lang"
                                        type="button"
                                        lang={pl ? 'en' : 'pl'}
                                        onclick={switchLang}
                                    >
                                        {pl ? 'English' : 'Polski'}
                                    </button>
                                {/if}
                                <div class="santu-theme"><ThemeSwitch /></div>
                            </div>
                        </div>
                    </details>
                </div>
            </div>
        </header>
        {#if isAccount}
            <!-- same tabs as on /rodzina, so that both look like one place -->
            <nav class="santu-tabs" aria-label="SantuOS ID">
                <a href="https://id.santuos.com/rodzina?lang={pl ? 'pl' : 'en'}">{s.family}</a>
                <a href="/auth/v1/account" aria-current="page">{s.account}</a>
            </nav>
        {/if}
        <div class="santu-content">{@render children()}</div>
        <footer class="santu-foot">
            <p>{s.tagline}</p>
            <nav aria-label={s.footer}>
                <a href="https://id.santuos.com/privacy">{s.privacy}</a>
                <a href="https://id.santuos.com/terms">{s.terms}</a>
                <a href="https://id.santuos.com/safety">{s.safety}</a>
                <a href="https://id.santuos.com/kontakt">{s.contact}</a>
            </nav>
        </footer>
    </div>
{:else}
    {@render children()}
{/if}

<style>
    .santu-shell {
        display: flex;
        flex-direction: column;
        width: 100%;
        min-height: 100dvh;
    }
    .santu-content {
        flex: 1;
        position: relative;
    }
    .santu-content > :global(main:not(#santu-page)) {
        padding-top: 28px;
    }
    /* the file input is hidden behind the picture, `:where` keeps the weight of the rule */
    .santu-content
        :global(input:not([type='checkbox']):not([type='radio']):not(:where([type='file']))) {
        min-height: 44px;
        padding: 10px 12px;
        color: var(--santu-ink);
        background: var(--santu-white);
        border: 1px solid var(--santu-line);
        border-radius: var(--santu-r-s);
    }
    .santu-content :global(input:focus-visible) {
        outline: 2px solid var(--santu-ring);
        outline-offset: 2px;
    }
    .santu-content :global(button.l1),
    .santu-content :global(button.l2),
    .santu-content :global(button.l3),
    .santu-content :global(button.l1d),
    .santu-content :global(button.l2d),
    .santu-content :global(button.l3d) {
        min-height: 44px;
        padding: 8px 14px;
        border-radius: var(--santu-r-s);
        font-size: 15px;
        font-weight: 500;
    }
    .santu-content :global(button.l1:not(:disabled)) {
        color: #fff;
        background: var(--santu-main);
        border-color: var(--santu-main);
    }
    .santu-content :global(button.l1:disabled) {
        color: var(--santu-mut);
        background: var(--santu-line);
        border-color: transparent;
    }
    .santu-content :global(button.l2:not(:disabled)) {
        color: var(--santu-link);
        background: var(--santu-white);
        border-color: var(--santu-line);
    }
    .santu-content :global(.theme-switch.absolute) {
        display: none;
    }
    .santu-header {
        padding: 14px 14px 0;
    }
    .santu-nav {
        display: grid;
        grid-template-columns: 1fr auto 1fr;
        align-items: center;
        width: min(1000px, 100%);
        min-height: 58px;
        margin: auto;
        padding: 6px 6px 6px 20px;
        border: 1px solid #ffffff2b;
        border-radius: var(--santu-r-l);
        background: var(--santu-panel);
        color: #fff;
        font-size: 15px;
        letter-spacing: -0.012em;
    }
    .santu-nav a,
    .santu-nav a:visited,
    .santu-lang {
        color: #d5d8e0;
        text-decoration: none;
    }
    .santu-nav a:hover,
    .santu-lang:hover,
    .santu-nav [aria-current] {
        color: #fff;
    }
    .santu-nav-left {
        display: flex;
        gap: 18px;
        white-space: nowrap;
    }
    .santu-nav-left [aria-current] {
        box-shadow: 0 2px 0 #ffc145;
    }
    .santu-nav-right {
        display: flex;
        justify-content: flex-end;
        align-items: center;
        gap: 6px;
    }
    .santu-nav .santu-logo,
    .santu-nav .santu-logo:visited {
        padding: 4px 14px;
        color: #fff;
        white-space: nowrap;
        font-size: 23px;
        font-weight: 600;
        letter-spacing: -0.05em;
    }
    .santu-lang {
        min-width: 44px;
        min-height: 44px;
        padding: 0 8px;
        border: 0;
        background: none;
        cursor: pointer;
    }
    .santu-theme :global(button) {
        display: grid;
        place-items: center;
        width: 44px;
        height: 44px;
    }
    /* one half-filled circle for both modes, as on santuos.com */
    .santu-theme :global(.icon) {
        width: 18px;
        height: 18px;
        margin: 0;
        border: 2px solid #d5d8e0;
        border-radius: 50%;
        background: linear-gradient(90deg, transparent 50%, #d5d8e0 50%);
    }
    .santu-theme :global(.icon svg) {
        display: none;
    }
    .santu-menu {
        display: none;
        position: relative;
    }
    .santu-menu summary {
        display: grid;
        place-content: center;
        width: 44px;
        height: 44px;
        list-style: none;
        cursor: pointer;
        border-radius: var(--santu-r-s);
        background: #ffffff1c;
    }
    .santu-menu summary::-webkit-details-marker {
        display: none;
    }
    .santu-menu summary span {
        display: block;
        width: 20px;
        height: 2px;
        margin: 3.5px 0;
        background: #fff;
    }
    .santu-menu-links {
        position: absolute;
        z-index: 20;
        top: 58px;
        right: -7px;
        width: calc(100vw - 28px);
        max-width: 420px;
        padding: 14px 22px 18px;
        border: 1px solid #ffffff2b;
        border-radius: var(--santu-r-l);
        background: var(--santu-panel);
    }
    .santu-menu-links a {
        display: block;
        padding: 11px 0;
        font-size: 17px;
    }
    .santu-menu-tools {
        display: flex;
        justify-content: space-between;
        align-items: center;
        margin-top: 10px;
        padding-top: 10px;
        border-top: 1px solid #ffffff2b;
        font-size: 17px;
    }
    .santu-menu-tools .santu-lang {
        padding: 0;
    }
    .santu-tabs {
        display: flex;
        flex-wrap: wrap;
        gap: 8px;
        width: min(1000px, 100% - 48px);
        margin: 28px auto 0;
    }
    .santu-tabs a,
    .santu-tabs a:visited {
        display: inline-flex;
        align-items: center;
        min-height: 44px;
        padding: 0 20px;
        border-radius: 99px;
        color: var(--santu-ink);
        text-decoration: none;
        font-size: 16px;
        font-weight: 500;
        box-shadow: inset 0 0 0 1.5px var(--santu-mut);
    }
    .santu-tabs a[aria-current] {
        color: var(--santu-bg);
        background: var(--santu-ink);
        box-shadow: none;
    }
    .santu-foot {
        display: flex;
        flex-wrap: wrap;
        justify-content: space-between;
        gap: 14px 40px;
        width: min(1000px, 100% - 48px);
        margin: 0 auto;
        padding: 28px 0 40px;
        border-top: 1px solid var(--santu-line);
        font-size: 15px;
        letter-spacing: -0.012em;
    }
    .santu-foot p {
        margin: 0;
        color: var(--santu-mut);
    }
    .santu-foot nav {
        display: flex;
        flex-wrap: wrap;
        gap: 4px 22px;
    }
    .santu-foot a,
    .santu-foot a:visited {
        color: var(--santu-ink);
        text-decoration: none;
    }
    .santu-foot a:hover {
        text-decoration: underline;
    }
    .santu-nav :focus-visible,
    .santu-tabs :focus-visible,
    .santu-theme :global(button:focus-visible) {
        outline: 3px solid #ffc145;
        outline-offset: 3px;
    }
    @media (max-width: 860px) {
        .santu-nav {
            grid-template-columns: 1fr auto;
            padding-left: 8px;
        }
        .santu-nav-left,
        .santu-wide {
            display: none;
        }
        .santu-menu {
            display: block;
        }
    }
    @media (max-width: 600px) {
        .santu-foot {
            width: calc(100% - 44px);
        }
    }
</style>
