<script lang="ts">
    import type { Snippet } from 'svelte';
    import { useSantu } from '$lib5/santuText';
    import '../css/santu-forms.css';

    // The layout of all SantuOS ID login, registration and password pages: a large title with the
    // form below it, directly on the page background. `steps` adds "Step 1 of 3" for new accounts.
    let {
        title,
        steps = false,
        children,
    }: {
        title: string;
        steps?: boolean;
        children: Snippet;
    } = $props();

    let s = useSantu();
</script>

<main id="santu-page" class:withSteps={steps}>
    <div class="santu-col">
        <h1>{title}</h1>
        {@render children()}
    </div>

    {#if steps}
        <aside class="santu-steps" aria-label={s.step}>
            <h2>{s.step}</h2>
            <ol>
                {#each s.steps as name, i (name)}
                    <li class:now={i === 0} aria-current={i === 0 ? 'step' : undefined}>
                        <i>{i + 1}</i>
                        {name}
                    </li>
                {/each}
            </ol>
            <div class="santu-bar" aria-hidden="true">
                <p><b>{s.steps[0]}</b> <span>{s.step}</span></p>
                <div><i></i><i></i><i></i></div>
            </div>
        </aside>
    {/if}
</main>
