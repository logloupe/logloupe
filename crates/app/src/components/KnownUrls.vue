<script setup lang="ts">
// A site's known URLs, which the uncrawled and orphan reports compare the
// crawl with: fetch the sitemap, import a list, or forget them. Part of the
// site's settings (the edit form on the Sites screen).
import { computed, onBeforeUnmount, onMounted, ref, useTemplateRef, watch } from 'vue'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { open } from '@tauri-apps/plugin-dialog'
import { api, errorCode, errorMessage, inTauri, type KnownReport, type KnownStatus } from '../api'
import { state } from '../state'
import { fileName, formatNumber, formatUtc } from '../format'

const props = defineProps<{ slug: string }>()
const emit = defineEmits<{ changed: [] }>()
const toast = useToast()

const status = ref<KnownStatus | null>(null)
const url = ref('')
/** What is running: a sitemap fetch, an import or a clear. */
const working = ref<'sitemap' | 'import' | 'clear' | null>(null)
/** The address being asked for during a fetch. */
const fetching = ref('')
const error = ref('')
/** The sitemap was looked for and not found, so the address has to be typed. */
const needsAddress = ref(false)
const addressInput = useTemplateRef<{ inputRef?: HTMLInputElement | null }>('addressInput')
const notes = ref<string[]>([])
let unlisten: UnlistenFn | null = null

// Read through computed values: the template loses track of `status` being
// set once it is past the form's event handlers.
const hasSitemap = computed(() => !!status.value?.sitemap)
const refreshOn = computed(() => status.value?.refresh ?? true)

const summary = computed(() => {
  const s = status.value
  if (!s) return ''
  if (s.urls === 0) return 'None yet. Fetch the sitemap or import a list to fill the Uncrawled URLs and Orphan URLs reports.'
  const parts = [`${formatNumber(s.urls)} known`]
  if (s.sitemap) {
    const files = s.sitemap.sitemaps.length
    parts.push(
      `${formatNumber(s.sitemap.urls)} from the sitemap (${files} file${files === 1 ? '' : 's'}, fetched ${formatUtc(s.sitemap.at)})`,
    )
  }
  if (s.import) {
    parts.push(
      `${formatNumber(s.import.urls)} from ${s.import.source ? fileName(s.import.source) : 'a file'} (imported ${formatUtc(s.import.at)})`,
    )
  }
  return parts.join(' · ')
})

async function load() {
  status.value = null
  error.value = ''
  notes.value = []
  if (!props.slug) return
  try {
    status.value = await api.knownStatus(props.slug)
    url.value = status.value.sitemap?.source ?? ''
  } catch {
    // The site is in use (an ingest is running), so the panel stays hidden.
  }
}

/** Runs one change, then shows what it did and reloads the report. */
async function run(what: 'sitemap' | 'import', work: () => Promise<KnownReport>) {
  working.value = what
  state.busy = true
  error.value = ''
  notes.value = []
  fetching.value = ''
  try {
    const report = await work()
    status.value = report.status
    notes.value = report.notes
    toast.add({
      title: `Stored ${formatNumber(report.urls)} URLs from the ${what === 'sitemap' ? 'sitemap' : 'file'}`,
      description:
        report.added === null || report.removed === null
          ? undefined
          : `${formatNumber(report.added)} added and ${formatNumber(report.removed)} removed since the last one.`,
      color: 'success',
    })
    emit('changed')
  } catch (e) {
    error.value = errorCode(e) === 'cancelled' ? 'Cancelled. The known URLs were left as they were.' : errorMessage(e)
  } finally {
    working.value = null
    state.busy = false
  }
}

async function fetchSitemap() {
  const slug = props.slug
  const address = url.value.trim() || null
  needsAddress.value = false
  await run('sitemap', () => api.knownSitemap(slug, address))
  // Looking for it failed: ask for the address, in the box it goes in.
  if (!address && error.value) {
    needsAddress.value = true
    addressInput.value?.inputRef?.focus()
  }
}

async function importList() {
  if (!inTauri) {
    toast.add({ title: 'Choosing a file only works inside the app', color: 'warning' })
    return
  }
  const picked = await open({
    multiple: false,
    title: 'Choose a list of URLs',
    filters: [{ name: 'URL lists', extensions: ['txt', 'csv', 'tsv', 'xml', 'gz'] }],
  })
  if (typeof picked !== 'string') return
  const slug = props.slug
  void run('import', () => api.knownImport(slug, picked))
}

async function setRefresh(on: boolean) {
  error.value = ''
  try {
    status.value = await api.knownSetRefresh(props.slug, on)
  } catch (e) {
    error.value = errorMessage(e)
  }
}

async function clear() {
  working.value = 'clear'
  error.value = ''
  notes.value = []
  try {
    await api.knownClear(props.slug)
    await load()
    emit('changed')
  } catch (e) {
    error.value = errorMessage(e)
  } finally {
    working.value = null
  }
}

watch(() => props.slug, load, { immediate: true })

onMounted(async () => {
  if (inTauri) unlisten = await listen<string>('known-progress', (event) => (fetching.value = event.payload))
})
onBeforeUnmount(() => unlisten?.())
</script>

<template>
  <section v-if="status" class="rounded-lg border border-default bg-default">
    <header class="flex items-start justify-between gap-4 border-b border-default px-4 py-2.5">
      <div class="min-w-0">
        <h2 class="text-sm font-semibold text-highlighted">Known URLs</h2>
        <p class="text-xs text-muted">{{ summary }}</p>
      </div>
      <UButton
        v-if="status.urls > 0"
        label="Forget all"
        size="xs"
        color="neutral"
        variant="ghost"
        class="shrink-0"
        :loading="working === 'clear'"
        :disabled="!!working"
        @click="clear"
      />
    </header>

    <form class="flex flex-wrap items-end gap-3 px-4 py-3" @submit.prevent="fetchSitemap">
      <UFormField
        class="min-w-64 flex-1"
        label="Sitemap address"
        help="Leave empty to look for it: the site's robots.txt first, then the usual addresses."
        :error="needsAddress && !url.trim() ? 'The sitemap could not be found. Type its address here and fetch again.' : undefined"
      >
        <UInput ref="addressInput" v-model="url" type="url" placeholder="https://www.example.com/sitemap.xml" class="w-full" :disabled="!!working" />
      </UFormField>
      <div class="flex gap-2 pb-6">
        <UButton
          type="submit"
          icon="i-lucide-cloud-download"
          label="Fetch sitemap"
          :loading="working === 'sitemap'"
          :disabled="!!working"
        />
        <UButton
          icon="i-lucide-file-up"
          label="Import a list"
          color="neutral"
          variant="outline"
          title="A text file with one address or path per line, a CSV file with a URL or Address column, or a saved sitemap"
          :loading="working === 'import'"
          :disabled="!!working"
          @click="importList"
        />
      </div>
    </form>

    <div v-if="hasSitemap" class="border-t border-default px-4 py-3">
      <USwitch
        :model-value="refreshOn"
        label="Keep the sitemap up to date"
        description="Fetches it again before an ingest or a log fetch when the stored copy is over a day old, as the bot IP ranges are. Each fetch records which URLs were added and removed, for the Sitemap changes report. Working offline skips it."
        :disabled="!!working"
        @update:model-value="setRefresh"
      />
    </div>

    <div v-if="working === 'sitemap'" class="flex items-center justify-between gap-4 border-t border-default px-4 py-2.5 text-sm">
      <span class="min-w-0 truncate text-muted" :title="fetching">{{ fetching ? `Fetching ${fetching}` : 'Starting…' }}</span>
      <UButton label="Cancel" size="xs" color="neutral" variant="outline" class="shrink-0" @click="api.cancelIngest()" />
    </div>

    <div v-if="error || notes.length" class="space-y-2 border-t border-default px-4 py-3">
      <UAlert v-if="error" color="error" variant="subtle" icon="i-lucide-triangle-alert" title="The known URLs were not changed" :description="error" />
      <UAlert v-for="note in notes" :key="note" color="warning" variant="subtle" icon="i-lucide-info" :title="note" />
    </div>
  </section>
</template>
