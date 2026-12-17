<script setup lang="ts">
export interface FilterOption {
  value: string;
  label: string;
}

const props = defineProps<{
  /** Prefix of the `data-testid`s: `<name>-field`, `<name>-option`, `<name>-clear`. */
  name: string;
  label: string;
  /** Shown while nothing is selected. */
  placeholder: string;
  selected: string[];
  options: FilterOption[];
  /** Adds a search field, matching the label and the value of the options. */
  searchPlaceholder?: string;
  emptyLabel?: string;
  /** Label of a selected value the options do not list (a set restored from the URL before its
   * facet loads); defaults to the value. */
  fallbackLabel?: (value: string) => string;
}>();

const emit = defineEmits<{
  toggle: [value: string];
}>();

defineSlots<{
  /** Leading icon of a chip or an option. */
  icon?: (props: { value: string; chip: boolean }) => unknown;
}>();

const open = ref(false);
const query = ref('');
const el = ref<HTMLElement | null>(null);

onClickOutside(el, () => {
  open.value = false;
});

const labelOf = (value: string) =>
  props.options.find((o) => o.value === value)?.label ?? props.fallbackLabel?.(value) ?? value;

const shownOptions = computed(() => {
  const q = query.value.toLowerCase();
  if (!q) return props.options;
  return props.options.filter(
    (o) => o.label.toLowerCase().includes(q) || o.value.toLowerCase().includes(q),
  );
});

const toggleOpen = () => {
  open.value = !open.value;
  if (!open.value) query.value = '';
};

const clear = () => {
  [...props.selected].forEach((value) => emit('toggle', value));
};
</script>

<template>
  <div class="flex flex-col gap-2">
    <span
      class="text-2xs font-mono font-medium tracking-widest whitespace-nowrap text-slate-400 uppercase dark:text-slate-500"
      >{{ label }}</span
    >
    <div ref="el" class="relative">
      <button
        type="button"
        :data-testid="`${name}-field`"
        :class="[
          'flex min-h-[42px] w-full cursor-pointer items-center gap-2 rounded-xl border border-solid border-slate-400/50 bg-slate-200/50 py-2 pr-2.5 pl-3 text-left transition-[border-color,box-shadow,background] duration-150 hover:bg-slate-200 dark:border-white/15 dark:bg-black/20 dark:hover:bg-black/30',
          open ? 'border-primary/40 ring-primary/10 ring-4' : '',
        ]"
        aria-haspopup="listbox"
        :aria-expanded="open"
        @click="toggleOpen"
      >
        <span
          v-if="selected.length === 0"
          class="flex-1 text-sm text-slate-400 dark:text-slate-500"
          >{{ placeholder }}</span
        >
        <span v-else class="flex min-w-0 flex-1 flex-wrap gap-1.5">
          <span
            v-for="value in selected"
            :key="value"
            class="border-primary/30 bg-primary/10 text-primary-ink inline-flex max-w-full items-center gap-1.5 rounded-lg border py-0.5 pr-1 pl-2 text-xs font-medium"
          >
            <slot name="icon" :value="value" :chip="true" />
            <span class="max-w-[120px] overflow-hidden text-ellipsis whitespace-nowrap">{{
              labelOf(value)
            }}</span>
            <i
              class="text-primary-ink hover:bg-primary/20 grid h-4 w-4 flex-none cursor-pointer place-items-center rounded opacity-70 hover:opacity-100"
              role="button"
              :aria-label="`Retirer ${labelOf(value)}`"
              @click.stop="emit('toggle', value)"
            >
              <Icon name="lucide:x" :size="11" />
            </i>
          </span>
        </span>
        <span
          :class="[
            'inline-flex flex-none text-slate-400 transition-transform duration-200 dark:text-slate-500',
            open ? 'rotate-180' : '',
          ]"
        >
          <Icon name="lucide:chevron-down" :size="16" />
        </span>
      </button>

      <Transition name="cbx-pop">
        <div
          v-if="open"
          class="absolute top-[calc(100%+8px)] right-0 left-0 z-40 rounded-xl border border-slate-300 bg-white p-2.5 shadow-2xl dark:border-white/15 dark:bg-zinc-800"
          role="listbox"
          aria-multiselectable="true"
        >
          <div
            v-if="searchPlaceholder"
            class="flex items-center gap-2 rounded-lg border border-slate-200 bg-slate-100 px-3 py-2 dark:border-white/10 dark:bg-black/20"
          >
            <Icon
              name="lucide:search"
              :size="15"
              class="shrink-0 text-slate-400 dark:text-slate-500"
            />
            <input
              v-model="query"
              :placeholder="searchPlaceholder"
              class="min-w-0 flex-1 border-0 bg-transparent text-sm text-slate-800 outline-none placeholder:text-slate-400 dark:text-slate-100 dark:placeholder:text-slate-500"
            />
          </div>

          <div
            :class="[
              'flex max-h-60 flex-col gap-0.5 overflow-x-hidden overflow-y-auto [scrollbar-width:none] [&::-webkit-scrollbar]:hidden',
              searchPlaceholder ? 'mt-2' : '',
            ]"
          >
            <div
              v-if="shownOptions.length === 0 && emptyLabel"
              class="px-1 py-4 text-center text-xs text-slate-300 dark:text-slate-600"
            >
              {{ emptyLabel }}
            </div>
            <button
              v-for="option in shownOptions"
              :key="option.value"
              type="button"
              :data-testid="`${name}-option`"
              :class="[
                'group grid w-full cursor-pointer items-center gap-2.5 rounded-lg px-2.5 py-2 text-left transition-colors duration-100',
                $slots.icon ? 'grid-cols-[24px_1fr]' : 'grid-cols-1',
                selected.includes(option.value)
                  ? 'on bg-primary/10'
                  : 'hover:bg-slate-100 dark:hover:bg-zinc-700',
              ]"
              role="option"
              :aria-selected="selected.includes(option.value)"
              @click="emit('toggle', option.value)"
            >
              <span
                v-if="$slots.icon"
                class="group-[.on]:text-primary-ink grid place-items-center text-slate-600 dark:text-slate-300"
              >
                <slot name="icon" :value="option.value" :chip="false" />
              </span>
              <span
                class="group-[.on]:text-primary-ink min-w-0 overflow-hidden text-sm text-ellipsis whitespace-nowrap text-slate-800 group-[.on]:font-medium dark:text-slate-100"
                >{{ option.label }}</span
              >
            </button>
          </div>

          <button
            v-if="selected.length > 0"
            type="button"
            :data-testid="`${name}-clear`"
            class="hover:border-primary/30 hover:bg-primary/10 hover:text-primary-ink mt-2 w-full cursor-pointer rounded-lg border border-slate-200 bg-black/10 p-2 font-mono text-xs font-semibold tracking-wide text-slate-400 transition-all duration-150 dark:border-white/10 dark:text-slate-500"
            @click="clear"
          >
            Tout effacer ({{ selected.length }})
          </button>
        </div>
      </Transition>
    </div>
  </div>
</template>

<style scoped>
.cbx-pop-enter-active,
.cbx-pop-leave-active {
  transition:
    opacity 0.14s ease,
    transform 0.14s ease;
}

.cbx-pop-enter-from,
.cbx-pop-leave-to {
  opacity: 0;
  transform: translateY(-4px);
}
</style>
