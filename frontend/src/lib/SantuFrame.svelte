<script lang="ts">
    import type { Snippet } from 'svelte';
    import { page } from '$app/state';
    import { useLang } from '$state/language.svelte';
    import ThemeSwitch from '$lib5/ThemeSwitch.svelte';
    import tokens from '$lib5/santuTokens.json';

    let { children }: { children: Snippet } = $props();
    let pl = $derived(useLang() === 'pl');
    // Do not change the administrative interface or authentication forms.
    let showFrame = $derived(!page.url.pathname.includes('/admin'));
    let website = $derived(pl ? 'https://santuos.com/' : 'https://santuos.com/en/');
    let nav = $derived(tokens.navigation.map((item) => ({
        href: item.id === 'index' ? website
            : item.id === 'alpha' ? `${website}alpha.html`
            : item.id === 'app' ? `${website}app.html`
            : item.id === 'search' ? `https://search.santuos.com/?lang=${pl ? 'pl' : 'en'}`
            : item.url,
        label: pl ? item.pl : item.en,
    })));
</script>

{#if showFrame}
    <div class="santu-shell">
        <header class="santu-header">
            <nav class="santu-nav" aria-label={pl ? 'Nawigacja SantuOS' : 'SantuOS navigation'}>
                <div class="santu-nav-left">
                    {#each nav.slice(0, 3) as item (item.href)}
                        <a href={item.href}>{item.label}</a>
                    {/each}
                </div>
                <a class="santu-logo" href="https://id.santuos.com/" aria-label="SantuOS ID">SantuOS <span>ID</span></a>
                <div class="santu-nav-right">
                    <div class="santu-theme"><ThemeSwitch /></div>
                    <a class="santu-download" href={`${website}#pobierz`}>{pl ? 'Pobierz alfę' : 'Download alpha'}</a>
                    <details class="santu-menu">
                        <summary aria-label={pl ? 'Otwórz menu' : 'Open menu'}><span></span><span></span></summary>
                        <div class="santu-menu-links">
                            {#each nav as item (item.href)}<a href={item.href}>{item.label}</a>{/each}
                        </div>
                    </details>
                </div>
            </nav>
        </header>
        <aside class="santu-notice" role="note">
            {pl ? 'Wersja deweloperska — nie jest jeszcze przeznaczona do codziennego użytku.' : 'Developer version — not yet intended for everyday use.'}
        </aside>
        <div class="santu-content">{@render children()}</div>
        <footer class="santu-foot">
            <nav aria-label={pl ? 'Nawigacja w stopce' : 'Footer navigation'}>
                {#each nav as item (item.href)}<a href={item.href}>{item.label}</a>{/each}
                <a href="https://id.santuos.com/about">{pl ? 'O projekcie' : 'About'}</a>
                <a href="https://id.santuos.com/privacy">{pl ? 'Prywatność' : 'Privacy'}</a>
                <a href="https://id.santuos.com/terms">{pl ? 'Regulamin' : 'Terms'}</a>
                <a href="https://id.santuos.com/safety">{pl ? 'Bezpieczeństwo' : 'Safety'}</a>
                <a href="https://id.santuos.com/kontakt">{pl ? 'Kontakt' : 'Contact'}</a>
            </nav>
        </footer>
    </div>
{:else}
    {@render children()}
{/if}

<style>
    .santu-shell { display:flex; flex-direction:column; width:100%; min-height:100dvh; }
    .santu-content { flex:1; position:relative; }
    .santu-content :global(input:not([type=checkbox]):not([type=radio]):not([type=file])) { min-height:44px; padding:10px 12px; color:var(--santu-ink); background:var(--santu-white); border:1px solid var(--santu-line); border-radius:var(--santu-r-s); }
    .santu-content :global(input:focus-visible) { outline:2px solid var(--santu-ring); outline-offset:2px; }
    .santu-content :global(button.l1), .santu-content :global(button.l2), .santu-content :global(button.l3), .santu-content :global(button.l1d), .santu-content :global(button.l2d), .santu-content :global(button.l3d) { min-height:44px; padding:8px 14px; border-radius:var(--santu-r-s); font-size:15px; font-weight:500; }
    .santu-content :global(button.l1:not(:disabled)) { color:#12151f; background:#ffc145; border-color:#ffc145; }
    .santu-content :global(button.l1:not(:disabled):hover) { background:#f2b233; border-color:#f2b233; }
    .santu-content :global(button.l1:disabled) { color:var(--santu-mut); background:var(--santu-line); border-color:transparent; }
    .santu-content :global(button.l2:not(:disabled)) { color:var(--santu-link); background:var(--santu-white); border-color:var(--santu-line); }
    .santu-content :global(.theme-switch.absolute) { display:none; }
    /* Konto i pozostałe widoki po zalogowaniu: czcionka, zakładki, karta i tabele w brandbooku */
    .santu-content :global(button), .santu-content :global(input), .santu-content :global(select), .santu-content :global(textarea) { font-family:inherit; }
    .santu-content :global(.tabs) { gap:6px; padding:6px; background:var(--santu-white); border:1px solid var(--santu-line); border-radius:var(--santu-r-m); }
    .santu-content :global(.tab) { padding:8px 14px; min-height:36px; border-radius:var(--santu-r-s); color:var(--santu-mut); background:transparent; font-weight:500; }
    .santu-content :global(.tab:hover) { color:var(--santu-ink); }
    .santu-content :global(.tab[data-selected='true']) { color:#f3f4f6; background:#12151f; }
    :global(body.theme-dark) .santu-content :global(.tab[data-selected='true']) { background:#f1f3f8; color:#12151f; }
    .santu-content :global(.wide) { background:var(--santu-white); border:1px solid var(--santu-line); border-radius:var(--santu-r-2xl) !important; margin:20px auto; max-width:1100px; }
    .santu-content :global(form.avatar) { width:112px !important; height:112px !important; margin:8px auto 18px !important; border-radius:var(--santu-r-2xl) !important; background:var(--santu-soft) !important; color:var(--santu-soft-ink) !important; }
    .santu-content :global(main > div > .container:not(.theme-switch)) { background:var(--santu-white) !important; border:1px solid var(--santu-line); border-radius:var(--santu-r-2xl) !important; box-shadow:none !important; padding:22px; margin-top:28px; min-width:min(400px, calc(100% - 28px)); }
    .santu-content :global(form.avatar label) { width:112px !important; height:112px !important; }
    .santu-content :global(form.avatar label svg) { width:112px !important; height:112px !important; padding:34px; box-sizing:border-box; opacity:0 !important; transition:opacity .15s; }
    .santu-content :global(form.avatar:hover label svg), .santu-content :global(form.avatar:focus-within label svg) { opacity:.6 !important; }
    .santu-content :global(form.avatar *) { color:var(--santu-soft-ink) !important; font-size:40px !important; font-weight:500 !important; }
    .santu-content :global(.info) { border-right-color:var(--santu-line); }
    .santu-content :global(h1), .santu-content :global(h2), .santu-content :global(h3) { font-family:inherit; font-weight:500; letter-spacing:-.02em; }
    .santu-content :global(a) { color:var(--santu-link); }
    .santu-content :global(button.l1d:not(:disabled)), .santu-content :global(button.l2d:not(:disabled)) { border-radius:var(--santu-r-m); }
    .santu-content :global(button.l3:not(:disabled)), .santu-content :global(button.l3d:not(:disabled)) { color:var(--santu-note); border-color:var(--santu-line); background:var(--santu-white); }
    .santu-header { padding:14px 14px 0; }
    .santu-nav { display:grid; grid-template-columns:1fr auto 1fr; align-items:center; gap:12px; max-width:880px; min-height:58px; margin:auto; padding:6px 6px 6px 20px; border:1px solid #ffffff2b; border-radius:14px; background:#12151f; color:#fff; }
    .santu-nav a, .santu-nav a:visited { color:#fff; text-decoration:none; }
    .santu-nav a:hover { color:#ffc145; }
    .santu-nav-left, .santu-nav-right { display:flex; align-items:center; gap:18px; }
    .santu-nav-left { font-size:14px; }
    .santu-nav-right { justify-content:flex-end; gap:8px; }
    .santu-logo { white-space:nowrap; font-size:23px; font-weight:600; letter-spacing:-.05em; }
    .santu-logo span { font-size:14px; letter-spacing:0; color:#ffc145; }
    .santu-nav a.santu-download, .santu-nav a.santu-download:visited, .santu-nav a.santu-download:hover { color:#12151f; }
    .santu-download, .santu-nav .santu-download:visited { padding:10px 16px; border-radius:9px; background:#ffc145; color:#12151f; font-size:14px; font-weight:600; white-space:nowrap; }
    .santu-menu { position:relative; }
    .santu-menu summary { list-style:none; cursor:pointer; padding:14px; border-radius:9px; }
    .santu-menu summary::-webkit-details-marker { display:none; }
    .santu-menu summary span { display:block; width:20px; height:2px; margin:4px 0; background:#fff; }
    .santu-menu-links { position:absolute; z-index:20; right:0; top:100%; min-width:190px; padding:10px; border:1px solid #ffffff2b; border-radius:14px; background:#12151f; }
    .santu-menu-links a { display:block; padding:8px 10px; white-space:nowrap; }
    .santu-notice { margin:16px auto 0; width:min(880px, calc(100% - 28px)); padding:12px 16px; border:1px solid #e8c474; border-radius:12px; background:#fff3d6; color:#6b4a00; font-size:14px; }
    :global(.theme-dark) .santu-notice { border-color:#5a4a1f; background:#2a2414; color:#f2cc78; }
    @media (prefers-color-scheme:dark) { :global(body:not(.theme-light)) .santu-notice { border-color:#5a4a1f; background:#2a2414; color:#f2cc78; } }
    .santu-foot { padding:24px max(16px, calc((100% - 880px)/2)); border-top:1px solid hsl(var(--bg-high)); }
    .santu-foot nav { display:flex; flex-wrap:wrap; gap:10px 20px; }
    .santu-foot a { color:hsl(var(--text)); font-size:14px; text-decoration:none; }
    .santu-foot a:hover { color:hsl(var(--action)); text-decoration:underline; }
    .santu-nav :global(button), .santu-nav :global(svg) { color:#fff; }
    .santu-nav a:focus-visible, .santu-menu summary:focus-visible { outline:3px solid #ffc145; outline-offset:3px; }
    @media (max-width:780px) { .santu-nav { grid-template-columns:1fr auto; padding-left:14px; } .santu-nav-left { display:none; } }
    @media (max-width:400px) { .santu-download { padding:10px; font-size:12px; } .santu-nav-right { gap:2px; } }
    @media (max-width:360px) { .santu-logo { font-size:20px; } .santu-menu summary { padding:10px; } }
</style>
