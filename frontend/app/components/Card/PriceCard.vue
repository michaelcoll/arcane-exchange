<script setup lang="ts">
import type { PriceHistoryEntry } from '~/bindings/PriceHistoryEntry';

const props = withDefaults(
  defineProps<{
    foil: boolean;
    /** `null` when the read of the history failed. */
    history?: PriceHistoryEntry[] | null;
    pending?: boolean;
  }>(),
  { history: () => [], pending: false },
);

const last = computed(() => props.history?.at(-1));

const amount = (cents?: number) => (cents === undefined ? '—' : formatPrice(cents));

const variation = computed(() => {
  const trend = priceTrend(props.history ?? []);
  return trend.hasEnoughHistory ? trend.variation : null;
});
</script>

<template>
  <!-- A fixed height: the waiting card holds the place of the loaded ones. -->
  <div class="flex h-60 flex-col gap-2 rounded-xl border px-3.5 py-3">
    <div class="flex h-11 items-start justify-between gap-3">
      <div v-if="!pending" class="flex flex-col gap-1">
        <span
          class="text-2xs flex items-center gap-1.5 font-mono font-medium tracking-widest whitespace-nowrap text-slate-400 uppercase dark:text-slate-500"
        >
          {{ foil ? 'Tendance foil' : 'Tendance normale' }}
          <CardFoilTag v-if="foil" />
        </span>
        <span
          data-testid="card-trend-price"
          class="font-mono text-xl leading-6 font-bold"
          :class="foil && 'text-foil-ink'"
          >{{ amount(last?.trend) }}</span
        >
      </div>
      <div
        v-if="!pending"
        class="flex flex-col items-end gap-1 font-mono text-xs whitespace-nowrap text-slate-500 dark:text-slate-400"
      >
        <span>
          bas <b class="text-slate-800 dark:text-slate-100">{{ amount(last?.low) }}</b>
        </span>
        <span>
          moyenne <b class="text-slate-800 dark:text-slate-100">{{ amount(last?.avg) }}</b>
        </span>
      </div>
    </div>

    <div class="min-h-0 flex-1">
      <div
        v-if="history === null"
        class="text-2xs flex h-full items-center justify-center font-mono tracking-wide text-slate-400 uppercase dark:text-slate-500"
      >
        Historique indisponible
      </div>
      <PriceTrendGraph
        v-else
        :entries="history"
        :pending="pending"
        :tint="foil ? 'foil' : undefined"
        detail
      />
    </div>

    <!-- On a narrow screen the source wraps, and the curve gives up the line. -->
    <div
      class="text-2xs flex min-h-4 items-end justify-between gap-2 font-mono text-slate-400 dark:text-slate-500"
    >
      <span v-if="!pending">30 derniers jours · Cardmarket</span>
      <span
        v-if="variation"
        data-testid="card-variation"
        class="shrink-0 text-xs whitespace-nowrap"
        :class="variation.positive ? 'text-primary' : 'text-red-500 dark:text-red-400'"
      >
        {{ variation.positive ? '▴' : '▾' }}
        {{ variation.pctLabel }}
      </span>
    </div>
  </div>
</template>
