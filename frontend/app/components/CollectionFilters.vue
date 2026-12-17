<script setup lang="ts">
import type { Binder } from '~/bindings/Binder';
import type { RarityCode } from '~/bindings/RarityCode';
import type { SetInfo } from '~/bindings/SetInfo';
import { NO_BINDER, NO_BINDER_LABEL } from '~/utils/card-criteria-url';
import { RARITY_LABELS, RARITY_ORDER } from '~/utils/rarity';
import { resolveSetName } from '~/utils/set';

const props = defineProps<{
  active: { rar: RarityCode[]; sets: string[]; binders?: string[] };
  setList: SetInfo[];
  /** The binders of the player; the field is hidden without any, and on a list with no filter. */
  binderList?: Pick<Binder, 'id' | 'name'>[];
  priceMin?: number;
  priceMax?: number;
  /** Selected bounds (€), when the page restores them; the slider bounds otherwise. */
  priceLo?: number;
  priceHi?: number;
}>();

const emit = defineEmits<{
  toggle: [k: 'rar' | 'sets' | 'binders', v: string];
  'price-change': [lo: number, hi: number];
}>();

const sliderMax = computed(() => props.priceMax ?? 150);

const lo = ref(props.priceMin ?? 0);
const hi = ref(props.priceMax ?? 150);

watch(
  () => props.priceLo ?? props.priceMin,
  (v) => {
    if (v != null) lo.value = v;
  },
  { immediate: true },
);
watch(
  () => props.priceHi ?? props.priceMax,
  (v) => {
    if (v != null) hi.value = v;
  },
  { immediate: true },
);

const pricePct = (v: number) => (v / sliderMax.value) * 100;

const onLoInput = (e: Event) => {
  const val = Number((e.target as HTMLInputElement).value);
  lo.value = Math.min(val, hi.value - 1);
  emit('price-change', lo.value, hi.value);
};
const onHiInput = (e: Event) => {
  const val = Number((e.target as HTMLInputElement).value);
  hi.value = Math.max(val, lo.value + 1);
  emit('price-change', lo.value, hi.value);
};

const chipClass = (r: RarityCode) =>
  props.active.rar.includes(r)
    ? 'text-primary-ink border-primary/30 bg-primary/10'
    : 'text-slate-600 dark:text-slate-300 bg-slate-100 dark:bg-white/5 border-slate-200 dark:border-white/10 hover:text-slate-800 dark:hover:text-slate-100 hover:border-slate-300 dark:hover:border-white/15 hover:bg-slate-50 dark:hover:bg-zinc-800';

const setOptions = computed(() => props.setList.map((s) => ({ value: s.code, label: s.name })));

const binderOptions = computed(() => [
  ...(props.binderList ?? []).map((b) => ({ value: b.id, label: b.name })),
  { value: NO_BINDER, label: NO_BINDER_LABEL },
]);
</script>

<template>
  <div class="flex h-full flex-col gap-4">
    <div class="flex flex-col gap-2">
      <span
        class="text-2xs font-mono font-medium tracking-widest whitespace-nowrap text-slate-400 uppercase dark:text-slate-500"
        >Rareté</span
      >
      <div class="flex flex-wrap gap-2">
        <button
          v-for="r in RARITY_ORDER"
          :key="r"
          :class="[
            'inline-flex cursor-pointer items-center gap-1.5 rounded-full border border-solid px-3 py-1.5 text-xs font-medium whitespace-nowrap transition-all duration-150 select-none',
            chipClass(r),
          ]"
          @click="emit('toggle', 'rar', r)"
        >
          {{ RARITY_LABELS[r] }}
        </button>
      </div>
    </div>

    <div class="flex flex-col gap-2">
      <span
        class="text-2xs font-mono font-medium tracking-widest whitespace-nowrap text-slate-400 uppercase dark:text-slate-500"
        >Plage de prix</span
      >
      <div
        class="rounded-xl border border-slate-400/50 bg-slate-200/50 px-3.5 pt-4 pb-3 dark:border-white/15 dark:bg-black/20"
      >
        <div class="relative h-5">
          <div
            class="absolute top-1/2 right-0 left-0 h-1 -translate-y-1/2 rounded-full bg-slate-300 dark:bg-zinc-700"
          />
          <div
            class="bg-primary absolute top-1/2 h-1 -translate-y-1/2 rounded-full"
            :style="{ left: pricePct(lo) + '%', right: 100 - pricePct(hi) + '%' }"
          />
          <input
            type="range"
            min="0"
            :max="sliderMax"
            :value="lo"
            :style="{ zIndex: lo > sliderMax * 0.92 ? 5 : 3 }"
            class="z-[3]"
            aria-label="Prix minimum"
            @input="onLoInput"
          />
          <input
            type="range"
            min="0"
            :max="sliderMax"
            :value="hi"
            class="z-[4]"
            aria-label="Prix maximum"
            @input="onHiInput"
          />
        </div>
        <div class="mt-3 flex justify-between gap-2">
          <span
            class="border-primary/30 bg-primary/10 text-primary-ink rounded-md border px-2.5 py-0.5 text-xs"
            >{{ lo }} €</span
          >
          <span class="font-mono text-xs text-slate-400 dark:text-slate-500">—</span>
          <span
            class="border-primary/30 bg-primary/10 text-primary-ink rounded-md border px-2.5 py-0.5 text-xs"
            >{{ hi }}{{ hi >= sliderMax ? '+' : '' }} €</span
          >
        </div>
      </div>
    </div>

    <FilterCombobox
      name="sets"
      label="Set / Extension"
      placeholder="Toutes les extensions"
      search-placeholder="Filtrer une extension…"
      empty-label="Aucune extension"
      :selected="active.sets"
      :options="setOptions"
      :fallback-label="(code) => resolveSetName(setList, code)"
      @toggle="(code) => emit('toggle', 'sets', code)"
    >
      <template #icon="{ value, chip }">
        <i :class="['ss', chip ? 'text-sm' : 'text-lg', `ss-${value.toLowerCase()}`]" />
      </template>
    </FilterCombobox>

    <FilterCombobox
      v-if="binderList && binderList.length > 0"
      name="binders"
      label="Binders"
      placeholder="Tous les binders"
      :selected="active.binders ?? []"
      :options="binderOptions"
      @toggle="(id) => emit('toggle', 'binders', id)"
    />
  </div>
</template>

<style scoped>
input[type='range'] {
  position: absolute;
  left: 0;
  right: 0;
  top: 0;
  width: 100%;
  height: 20px;
  margin: 0;
  -webkit-appearance: none;
  appearance: none;
  background: none;
  pointer-events: none;
}

input[type='range']::-webkit-slider-thumb {
  -webkit-appearance: none;
  appearance: none;
  pointer-events: auto;
  width: 16px;
  height: 16px;
  border-radius: 50%;
  cursor: grab;
  background: radial-gradient(circle at 35% 30%, #fff, var(--primary));
  border: 1px solid var(--primary);
  box-shadow:
    0 0 0 3px var(--primary-fill),
    0 2px 6px rgba(0, 0, 0, 0.5);
  transition: box-shadow 0.15s;
}

input[type='range']::-webkit-slider-thumb:active {
  cursor: grabbing;
  box-shadow:
    0 0 0 5px var(--primary-fill),
    0 2px 6px rgba(0, 0, 0, 0.5);
}

input[type='range']::-moz-range-thumb {
  pointer-events: auto;
  width: 16px;
  height: 16px;
  border-radius: 50%;
  cursor: grab;
  background: radial-gradient(circle at 35% 30%, #fff, var(--primary));
  border: 1px solid var(--primary);
  box-shadow:
    0 0 0 3px var(--primary-fill),
    0 2px 6px rgba(0, 0, 0, 0.5);
}
</style>
