<script setup lang="ts">
defineProps<{
  code: string;
}>();
</script>

<template>
  <span
    class="text-2xs inline-flex h-5 shrink-0 items-center rounded-md border border-slate-300 bg-slate-100 px-1.5 font-mono font-bold text-slate-600 dark:border-white/15 dark:bg-white/5 dark:text-slate-400"
    >{{ code.toUpperCase() }}</span
  >
</template>
