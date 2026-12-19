<script setup lang="ts">
const props = defineProps<{
  /** Whether the player may already own cards: the import then asks for a confirmation first. */
  hasCollection: boolean;
}>();

const emit = defineEmits<{
  close: [];
  completed: [];
}>();

const { importCards, getCardImport, listCardImports } = useCollectionService();

const importLoading = ref(false);
const isDragging = ref(false);
const fileInputRef = ref<HTMLInputElement | null>(null);
const {
  step: importStep,
  status: importStatus,
  error: importError,
  wasAlreadyRunning: importWasAlreadyRunning,
  progressPercent: importProgressPercent,
  failureMessage: importFailureMessage,
  pendingCsv: importPendingCsv,
  submit: submitImport,
  confirmReplace: confirmImportReplace,
  cancelReplace: cancelImportReplace,
  stopPolling: stopImportPolling,
  reset: resetImportFlow,
} = useCardImportFlow(
  { importCards, getCardImport, listCardImports },
  {
    onCompleted: () => emit('completed'),
    hasCollection: () => props.hasCollection,
  },
);

onBeforeUnmount(stopImportPolling);

const closeImport = () => {
  stopImportPolling();
  emit('close');
};

const handleFile = async (file: File) => {
  if (!file.name.endsWith('.csv')) {
    importError.value = 'Le fichier doit être au format .csv';
    return;
  }
  importLoading.value = true;
  try {
    const csv = await file.text();
    await submitImport(csv);
  } finally {
    importLoading.value = false;
    if (fileInputRef.value) fileInputRef.value.value = '';
  }
};

const onFileInputChange = (e: Event) => {
  const file = (e.target as HTMLInputElement).files?.[0];
  if (file) handleFile(file);
};

const onDrop = (e: DragEvent) => {
  e.preventDefault();
  isDragging.value = false;
  const file = e.dataTransfer?.files[0];
  if (file) handleFile(file);
};

const onDragOver = (e: DragEvent) => {
  e.preventDefault();
  isDragging.value = true;
};

const onDragLeave = () => {
  isDragging.value = false;
};
</script>

<template>
  <div
    class="fixed inset-0 z-[80] grid animate-[fade_0.2s_ease] place-items-center bg-black/60 p-5 backdrop-blur-sm"
    @click="closeImport"
  >
    <div
      class="w-full max-w-[480px] animate-[pop_0.26s_cubic-bezier(0.3,1.2,0.4,1)] rounded-3xl border border-slate-300 bg-white p-6 shadow-2xl dark:border-white/15 dark:bg-zinc-900"
      @click.stop
    >
      <div class="mb-1 flex items-center justify-between">
        <h3 class="font-display text-xl font-semibold tracking-tight">Importer depuis ManaBox</h3>
        <button
          class="hover:ring-primary/10 grid h-9 w-9 place-items-center rounded-lg border border-slate-200 bg-slate-100 text-slate-600 transition-all duration-150 hover:border-slate-300 hover:bg-slate-50 hover:text-slate-800 hover:ring-4 dark:border-white/10 dark:bg-white/5 dark:text-slate-300 dark:hover:border-white/15 dark:hover:bg-zinc-800 dark:hover:text-slate-100"
          @click="closeImport"
        >
          <Icon name="lucide:x" :size="16" />
        </button>
      </div>

      <template v-if="importStep === 'idle' && importPendingCsv !== null">
        <p class="mt-0 text-sm text-slate-600 dark:text-slate-300">
          Ta collection sera <strong>entièrement remplacée</strong> par ce fichier, y compris ce que
          tu as saisi sur la plateforme. Cette action est irréversible.
        </p>
        <div class="mt-4 flex justify-end gap-2">
          <button
            class="cursor-pointer rounded-xl bg-slate-100 px-4 py-2 text-sm transition-colors hover:bg-slate-200 dark:bg-zinc-800 dark:hover:bg-zinc-700"
            @click="cancelImportReplace"
          >
            Annuler
          </button>
          <button
            class="cursor-pointer rounded-xl bg-red-500 px-4 py-2 text-sm font-bold text-white transition-colors hover:bg-red-600"
            @click="confirmImportReplace"
          >
            Tout remplacer
          </button>
        </div>
      </template>

      <template v-else-if="importStep === 'idle'">
        <p class="mt-0 text-sm text-slate-600 dark:text-slate-300">
          L'import sert à charger ta collection au départ, ou à la remettre à zéro : il remplace
          tout. Exporte ta collection en
          <span class="font-mono tracking-tight">.csv</span>
          depuis ManaBox, puis dépose-la ici.
        </p>
        <input
          ref="fileInputRef"
          type="file"
          accept=".csv"
          class="hidden"
          @change="onFileInputChange"
        />
        <div
          class="mt-2 flex cursor-pointer flex-col items-center gap-3 rounded-xl border-[1.5px] border-dashed p-8 transition-all duration-200"
          :class="
            isDragging
              ? 'border-primary/40 bg-primary/10'
              : 'hover:border-primary/40 hover:bg-primary/10 border-slate-300 bg-black/10 dark:border-white/15'
          "
          @click="fileInputRef?.click()"
          @drop="onDrop"
          @dragover="onDragOver"
          @dragleave="onDragLeave"
        >
          <Icon
            :name="importLoading ? 'lucide:loader-2' : 'lucide:upload'"
            :size="30"
            class="text-primary"
            :class="{ 'animate-spin': importLoading }"
          />
          <div class="flex flex-col items-center gap-1">
            <span class="font-semibold">{{
              importLoading ? 'Envoi en cours…' : 'Glisse ton fichier .csv ici'
            }}</span>
            <span v-if="!importLoading" class="text-xs text-slate-400 dark:text-slate-500"
              >ou clique pour parcourir</span
            >
          </div>
        </div>
        <p v-if="importError" class="mt-2.5 mb-0 text-sm text-red-400">
          {{ importError }}
        </p>
      </template>

      <template v-else-if="importStep === 'progress'">
        <p v-if="importWasAlreadyRunning" class="mt-0 text-sm text-amber-500">
          Un import est déjà en cours pour ton compte — voici sa progression :
        </p>
        <p v-else class="mt-0 text-sm text-slate-600 dark:text-slate-300">Import en cours…</p>
        <div
          class="mt-4 flex items-center justify-between text-sm text-slate-600 dark:text-slate-300"
        >
          <span
            >{{ importStatus?.processed_lines ?? 0 }} /
            {{ importStatus?.total_lines ?? 0 }} cartes</span
          >
          <span class="font-mono">{{ importProgressPercent }}%</span>
        </div>
        <div
          class="mt-2 h-2.5 w-full overflow-hidden rounded-full bg-slate-200 dark:bg-white/10"
          role="progressbar"
          :aria-valuenow="importProgressPercent"
          aria-valuemin="0"
          aria-valuemax="100"
        >
          <div
            class="bg-primary h-full rounded-full transition-[width] duration-300"
            :style="{ width: importProgressPercent + '%' }"
          />
        </div>
      </template>

      <template v-else-if="importStep === 'done' && importStatus?.status === 'completed'">
        <p class="mt-0 text-sm text-slate-600 dark:text-slate-300">
          <strong>{{ importStatus.total_lines }}</strong> carte(s) importée(s)
          <template v-if="importStatus.error_count > 0">
            — <strong>{{ importStatus.error_count }}</strong> ligne(s) ignorée(s)
          </template>
        </p>
        <ul
          v-if="importStatus.errors.length"
          class="mt-2 max-h-32 list-disc space-y-1 overflow-y-auto pl-5 text-xs text-amber-600 dark:text-amber-400"
        >
          <li v-for="e in importStatus.errors" :key="e.line">
            {{ importLineErrorMessage(e) }}
          </li>
        </ul>
        <button
          class="bg-primary hover:bg-primary-soft mt-4 inline-flex w-full items-center justify-center gap-2 rounded-xl border border-transparent px-4 py-2.5 text-sm leading-none font-bold whitespace-nowrap text-[var(--on-primary)] shadow-lg transition-all duration-150 hover:-translate-y-px active:translate-y-0"
          @click="closeImport"
        >
          Fermer
        </button>
      </template>

      <template v-else-if="importStep === 'done'">
        <p class="mt-0 text-sm text-red-400">
          {{ importFailureMessage }}
        </p>
        <button
          class="bg-primary hover:bg-primary-soft mt-4 inline-flex w-full items-center justify-center gap-2 rounded-xl border border-transparent px-4 py-2.5 text-sm leading-none font-bold whitespace-nowrap text-[var(--on-primary)] shadow-lg transition-all duration-150 hover:-translate-y-px active:translate-y-0"
          @click="resetImportFlow"
        >
          Réessayer
        </button>
      </template>
    </div>
  </div>
</template>
