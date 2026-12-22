<script setup lang="ts">
import type { PriceHistories } from '~/utils/price-history';

const props = defineProps<{
  histories: PriceHistories;
  /** The finish the carousel opens on, when it has a price card. */
  foil: boolean;
}>();

// A finish without any price has no card, unless none has one: the finish asked for then stays,
// empty. A finish whose read failed keeps its card.
const finishes = computed(() => {
  const shown = [false, true].filter((foil) => props.histories[Number(foil)]?.length !== 0);
  return shown.length > 0 ? shown : [props.foil];
});
const alone = computed(() => finishes.value.length === 1);

const shownFoil = ref(finishes.value.includes(props.foil) ? props.foil : finishes.value[0]!);

const track = ref<HTMLElement | null>(null);
// The finish a smooth scroll is heading to: the positions it goes through say nothing.
let heading: boolean | null = null;

const scrollPosition = (foil: boolean) => (foil ? (track.value?.scrollWidth ?? 0) : 0);

// Before the first paint, so that the carousel is never seen moving.
onMounted(() => {
  if (track.value) track.value.scrollLeft = scrollPosition(shownFoil.value);
});

const show = (foil: boolean) => {
  if (foil === shownFoil.value) return;
  heading = foil;
  shownFoil.value = foil;
  const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  track.value?.scrollTo({ left: scrollPosition(foil), behavior: reduced ? 'auto' : 'smooth' });
};

const onScroll = () => {
  const el = track.value;
  if (!el || alone.value) return;
  const max = el.scrollWidth - el.clientWidth;
  if (max <= 0) return;
  const foil = el.scrollLeft > max / 2;
  if (heading !== null && foil !== heading) return;
  heading = null;
  shownFoil.value = foil;
};

// A swipe or a wheel takes over the scroll under way.
const onUserScroll = () => {
  heading = null;
};

const cardClass = (foil: boolean) => {
  const shown = foil === shownFoil.value;
  return [
    foil
      ? 'origin-left bg-[linear-gradient(160deg,var(--foil-fill),transparent_55%)]'
      : 'origin-right',
    shown
      ? foil
        ? 'border-foil-line'
        : 'border-primary-line'
      : 'pointer-events-none scale-95 border-slate-300 opacity-45 dark:border-white/10',
  ];
};
</script>

<template>
  <div class="-mx-6 flex flex-col gap-2">
    <div
      ref="track"
      tabindex="-1"
      class="-mt-5 flex snap-x snap-mandatory scroll-px-6 gap-2.5 overflow-x-auto overscroll-x-contain px-6 pt-5 pb-0.5 [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
      @scroll="onScroll"
      @pointerdown="onUserScroll"
      @wheel.passive="onUserScroll"
    >
      <!-- The slide is never scaled, the card in it is: a scaled slide would shrink the
           scrollable width, and the scroll to the foil card would stop short. -->
      <div
        v-for="finish in finishes"
        :key="String(finish)"
        data-testid="price-card"
        class="min-w-0 shrink-0 grow-0"
        :class="[
          alone ? 'basis-full' : 'basis-[calc(100%-34px)]',
          finish ? 'snap-end' : 'snap-start',
          finish !== shownFoil && 'cursor-pointer',
        ]"
        :aria-hidden="finish !== shownFoil"
        @click="show(finish)"
      >
        <CardPriceCard
          class="bg-black/5 transition-[opacity,transform,border-color] duration-300 motion-reduce:transition-none dark:bg-zinc-900/60"
          :class="cardClass(finish)"
          :foil="finish"
          :history="histories[Number(finish)]"
        />
      </div>
    </div>
    <div v-if="!alone" class="flex items-center justify-center gap-1.5">
      <button
        v-for="finish in finishes"
        :key="String(finish)"
        type="button"
        data-testid="price-dot"
        class="focus-visible:outline-primary h-[7px] cursor-pointer rounded-full transition-[width,background-color] duration-200 focus-visible:outline-2 focus-visible:outline-offset-[3px] motion-reduce:transition-none"
        :class="
          finish !== shownFoil
            ? 'w-[7px] bg-[var(--ink-4)]'
            : ['w-[18px]', finish ? 'bg-foil' : 'bg-primary']
        "
        :aria-label="finish ? 'Afficher le prix foil' : 'Afficher le prix normal'"
        :aria-current="finish === shownFoil"
        @click="show(finish)"
      />
    </div>
  </div>
</template>
