<script lang="ts">
    import type { Snippet } from 'svelte';
    import { page } from '$app/state';
    import { useLang } from '$state/language.svelte';

    let { children }: { children: Snippet } = $props();

    let lang = useLang();
    let pl = lang === 'pl';
    // Panel admina zostaje bez ramki.
    let showFrame = $derived(!page.url.pathname.includes('/admin'));
</script>

{#if showFrame}
<div class="santu-shell">
    <header class="santu-top">
        <a class="santu-brand" href="https://id.santuos.com/" aria-label="SantuOS ID">
            <img src="/auth/v1/assets/santuos-robot.webp" alt="" width="36" height="44" />
            <svg class="wordmark" aria-hidden="true" focusable="false" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 230 76"><g class="brand-santu"><path transform="translate(0.00000 60) scale(0.026367188 -0.026367188)" d="M673.198 -23.12Q500.32 -23.12 372.461 30.86Q244.601 84.839 172.922 187.878Q101.242 290.917 95.122 438.235H358.155Q364.715 359.995 407.056 308.194Q449.397 256.394 518.337 230.794Q587.278 205.194 671.039 205.194Q759.08 205.194 826.441 232.074Q893.803 258.955 931.983 307.616Q970.164 356.277 970.164 420.159Q970.164 478.48 936.504 516.461Q902.843 554.442 842.322 580.562Q781.802 606.682 700.722 626.882L531.521 671.043Q345.401 718.803 240.542 816.143Q135.682 913.483 135.682 1071.202Q135.682 1202.961 206.922 1301.781Q278.162 1400.601 401.181 1455.3Q524.2 1510 680.079 1510Q839.318 1510 958.977 1454.94Q1078.636 1399.881 1146.296 1303.181Q1213.956 1206.482 1216.876 1081.603H958.163Q948.043 1177.645 872.342 1230.305Q796.64 1282.966 676.239 1282.966Q592.478 1282.966 531.676 1257.585Q470.875 1232.205 438.434 1187.964Q405.994 1143.723 405.994 1087.041Q405.994 1024.52 444.415 984.579Q482.836 944.638 541.416 920.658Q599.997 896.678 659.757 881.678L799.038 846.077Q881.715 826.478 959.975 793.078Q1038.234 759.679 1100.815 709.219Q1163.395 658.759 1200.135 587.079Q1236.876 515.399 1236.876 418.239Q1236.876 287.24 1170.136 187.62Q1103.397 88 977.357 32.44Q851.318 -23.12 673.198 -23.12Z"/><path transform="translate(35.12109 60) scale(0.026367188 -0.026367188)" d="M450.482 -23.12Q344.122 -23.12 259.062 15.26Q174.002 53.64 124.802 128.84Q75.601 204.04 75.601 314.4Q75.601 408.961 111.082 470.76Q146.562 532.56 207.362 569.58Q268.163 606.6 344.263 625.579Q420.363 644.559 501.602 653.119Q599.443 663.96 660.103 672.039Q720.763 680.119 749.463 698.019Q778.163 715.919 778.163 753.68V758.96Q778.163 814.201 755.943 852.442Q733.723 890.683 690.362 911.104Q647.001 931.524 583.039 931.524Q518.158 931.524 470.517 911.564Q422.876 891.603 392.775 859.683Q362.675 827.762 348.635 790.562L107.601 840.003Q140.882 939.123 209.923 1003.642Q278.963 1068.162 374.702 1100.081Q470.442 1132 581.999 1132Q660.677 1132 741.176 1113.281Q821.675 1094.561 888.895 1050.961Q956.115 1007.362 997.095 933.181Q1038.075 859.001 1038.075 747.439V0H789.443V154.16H778.882Q754.483 106.521 710.503 66.101Q666.523 25.68 602.043 1.28Q537.563 -23.12 450.482 -23.12ZM517.118 170.076Q597.68 170.076 656.421 201.877Q715.163 233.678 747.383 286.459Q779.603 339.24 779.603 401.12V533.443Q766.803 522.962 736.643 514.082Q706.482 505.202 668.701 498.282Q630.92 491.362 594.699 486.402Q558.478 481.442 533.198 478.082Q474.678 470.442 427.897 452.022Q381.116 433.601 354.315 401.141Q327.514 368.68 327.514 317.279Q327.514 268.998 352.115 236.298Q376.715 203.597 419.356 186.837Q461.997 170.076 517.118 170.076Z"/><path transform="translate(66.12891 60) scale(0.026367188 -0.026367188)" d="M397.754 654.882V0H137.842V1118H384.275L387.794 841.601H367.474Q413.794 986.522 505.055 1059.261Q596.315 1132 733.034 1132Q848.194 1132 934.094 1082.8Q1019.994 1033.601 1067.674 939.561Q1115.354 845.521 1115.354 710.72V0H855.442V670.882Q855.442 783.324 797.121 847.145Q738.8 910.966 636.558 910.966Q567.717 910.966 513.616 880.826Q459.515 850.685 428.635 793.584Q397.754 736.483 397.754 654.882Z"/><path transform="translate(99.16699 60) scale(0.026367188 -0.026367188)" d="M654.874 1118V914.325H20V1118ZM178.641 1384H438.553V314.837Q438.553 254.236 464.553 225.855Q490.554 197.475 550.395 197.475Q567.755 197.475 597.135 201.655Q626.514 205.835 644.555 209.835L685.514 9.24Q642.756 -4 598.077 -9.54Q553.398 -15.08 511.558 -15.08Q351.08 -15.08 264.86 64.84Q178.641 144.759 178.641 292.558Z"/><path transform="translate(118.23047 60) scale(0.026367188 -0.026367188)" d="M520.802 -14Q406.002 -14 319.602 35.2Q233.202 84.399 185.522 178.759Q137.842 273.119 137.842 407.28V1118H397.754V447.118Q397.754 334.676 456.395 270.855Q515.036 207.034 617.277 207.034Q686.478 207.034 740.079 237.174Q793.68 267.315 824.561 324.916Q855.442 382.517 855.442 463.118V1118H1115.994V0H868.921L866.041 276.399H885.722Q838.761 130.198 746.861 58.099Q654.961 -14 520.802 -14Z"/></g><g class="brand-os"><path transform="translate(151.29492 60) scale(0.026367188 -0.026367188)" d="M784 -20Q593 -20 443.5 72.5Q294 165 208 336.5Q122 508 122 744Q122 981 208 1152.5Q294 1324 443.5 1417Q593 1510 784 1510Q975 1510 1124 1417Q1273 1324 1358.5 1152.5Q1444 981 1444 744Q1444 508 1358.5 336.5Q1273 165 1124 72.5Q975 -20 784 -20ZM784 156Q917 156 1024.5 223.5Q1132 291 1195.5 422.5Q1259 554 1259 744Q1259 936 1195.5 1067.5Q1132 1199 1024.5 1266.5Q917 1334 784 1334Q650 1334 542 1266Q434 1198 370.5 1066.5Q307 935 307 744Q307 554 370.5 423Q434 292 542 224Q650 156 784 156Z"/><path transform="translate(192.58594 60) scale(0.026367188 -0.026367188)" d="M657 -26Q496 -26 377.5 26Q259 78 192 171.5Q125 265 116 390H311Q319 306 368 251.5Q417 197 493.5 170.5Q570 144 657 144Q758 144 838.5 177Q919 210 966 270Q1013 330 1013 409Q1013 481 972.5 526Q932 571 865 600Q798 629 718 651L538 702Q358 753 258 848Q158 943 158 1091Q158 1217 226 1311.5Q294 1406 410 1458Q526 1510 670 1510Q817 1510 930 1458Q1043 1406 1108.5 1316.5Q1174 1227 1178 1114H992Q979 1223 888 1282.5Q797 1342 664 1342Q568 1342 495.5 1310.5Q423 1279 383 1224.5Q343 1170 343 1100Q343 1022 391.5 974.5Q440 927 506.5 900.5Q573 874 627 859L776 818Q836 802 908.5 774Q981 746 1047 699.5Q1113 653 1155.5 581.5Q1198 510 1198 406Q1198 284 1134.5 186Q1071 88 950 31Q829 -26 657 -26Z"/></g></svg>
        </a>
        <a
            class="santu-pill"
            href="https://updates.santuos.com/"
            rel="noopener noreferrer"
            aria-label={pl ? 'Strona SantuOS' : 'SantuOS website'}
        >
            <img src="/auth/v1/assets/santuos-robot.webp" alt="" width="26" height="30" />
            <span>Santu<span class="os">OS</span></span>
        </a>
    </header>
    <aside class="santu-notice" role="note">
        <strong>
            {pl
                ? 'Wersja deweloperska — nie jest jeszcze przeznaczona do codziennego użytku.'
                : 'Developer version — not yet intended for everyday use.'}
        </strong>
    </aside>

<div class="santu-content">
    {@render children()}
</div>

    <footer class="santu-foot">
        <a href="https://id.santuos.com/about">{pl ? 'O projekcie' : 'About'}</a>
        <a href="https://id.santuos.com/privacy">{pl ? 'Polityka prywatności' : 'Privacy policy'}</a>
        <a href="https://id.santuos.com/terms">{pl ? 'Regulamin' : 'Terms'}</a>
        <a href="https://id.santuos.com/safety">{pl ? 'Bezpieczeństwo' : 'Safety'}</a>
        <a href="https://id.santuos.com/kontakt">{pl ? 'Kontakt' : 'Contact'}</a>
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
    .santu-top {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 1rem;
        padding: 0.6rem 1.25rem;
        border-bottom: 1px solid hsl(var(--bg-high));
        background: hsl(var(--bg));
    }
    .santu-brand {
        display: inline-flex;
        align-items: center;
        gap: 0.5rem;
        text-decoration: none;
    }
    .santu-brand img {
        height: 2.4rem;
        width: auto;
    }
    .santu-brand :global(.wordmark) {
        height: 1.7rem;
        width: auto;
    }
    .santu-brand :global(.brand-santu) {
        fill: hsl(var(--text-high));
    }
    .santu-brand :global(.brand-os) {
        fill: hsl(var(--action));
    }
    .santu-pill {
        display: inline-flex;
        align-items: center;
        gap: 0.4rem;
        padding: 0.2rem 0.75rem 0.2rem 0.45rem;
        border: 1px solid hsl(var(--bg-high));
        border-radius: 10px;
        color: hsl(var(--text-high));
        font-weight: 600;
        font-size: 0.95rem;
        text-decoration: none;
    }
    .santu-pill:hover {
        border-color: hsl(var(--action));
    }
    .santu-pill img {
        height: 1.8rem;
        width: auto;
    }
    .santu-pill .os {
        color: hsl(var(--action));
    }
    .santu-notice {
        margin: 0.75rem 1.25rem 0;
        padding: 0.65rem 1rem;
        border: 1px solid hsl(var(--action) / 0.5);
        border-left-width: 4px;
        border-radius: 8px;
        background: hsl(var(--action) / 0.1);
        color: hsl(var(--text-high));
        font-size: 0.9rem;
    }
    .santu-foot {
        display: flex;
        flex-wrap: wrap;
        justify-content: center;
        gap: 0.5rem 1.25rem;
        padding: 1rem 1.25rem 1.5rem;
        border-top: 1px solid hsl(var(--bg-high));
    }
    .santu-foot a {
        color: hsl(var(--text-high));
        font-size: 0.9rem;
        font-weight: 600;
        text-decoration: none;
    }
    .santu-foot a:hover {
        color: hsl(var(--action));
    }
</style>
