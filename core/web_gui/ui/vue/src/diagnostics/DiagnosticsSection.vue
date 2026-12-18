<script setup lang="ts">
// The "Diagnostics" section: the checks, the summary and the specialist block.
import { computed, inject } from "vue";
import { diagnosticRows } from "./diag-checks.ts";
import { STORE_KEY } from "../core/store.ts";
import Card from "../common/ui/Card.vue";
import Stack from "../common/ui/Stack.vue";
import ButtonRow from "../common/ui/ButtonRow.vue";
import DiagChecks from "./DiagChecks.vue";
import DiagSpecialist from "./DiagSpecialist.vue";
import DiagTabs from "./DiagTabs.vue";
import LogSection from "../log/LogSection.vue";
import {
  DIAG_EVENTS_EMPTY, DIAG_EVENTS_TITLE, DIAG_FULL_LOG_LINK, DIAG_LOADING, DIAG_STATE_TITLE, DIAG_STORE_MISSING, DIAG_SUMMARY_BTN,
  DIAG_SUMMARY_LABEL,
} from "./diag-texts.ts";
import { useDiagnostics } from "./use-diagnostics.ts";

const store = inject(STORE_KEY);
if (!store) throw new Error(DIAG_STORE_MISSING);
const d = useDiagnostics(store);
const { form, events, copySummary } = d;
const checks = computed(() => diagnosticRows(store));
</script>

<template>
  <div id="diagnostics-root">
    <DiagTabs :active="store.diagTab" />
    <LogSection v-if="store.diagTab === 'log'" />
    <Card v-else-if="store.state === null"><p class="hint">{{ DIAG_LOADING }}</p></Card>
    <template v-else>
      <Card :title="DIAG_STATE_TITLE">
        <DiagChecks :checks="checks" />
      </Card>
      <Card :title="DIAG_EVENTS_TITLE">
       <Stack gap="m">
        <ul v-if="events.length" class="diag-list" role="list" :aria-label="DIAG_EVENTS_TITLE">
          <li v-for="e in events" :key="e.seq" class="event-row">
            <span class="mono">{{ e.time }}</span> <span class="badge">{{ e.tag }}</span> <span>{{ e.text }}</span>
          </li>
        </ul>
        <p v-else class="hint" role="status">{{ DIAG_EVENTS_EMPTY }}</p>
        <p class="hint"><a href="#log">{{ DIAG_FULL_LOG_LINK }}</a></p>
       </Stack>
      </Card>
      <Card>
       <Stack gap="m">
        <ButtonRow>
          <button type="button" class="btn" id="diag-summary-btn" :disabled="form.summary.busy" @click="copySummary">{{ DIAG_SUMMARY_BTN }}</button>
        </ButtonRow>
        <p v-if="form.summary.status" class="hint" role="status">{{ form.summary.status }}</p>
        <textarea v-if="form.summary.fallback" class="mono" readonly :aria-label="DIAG_SUMMARY_LABEL" :value="form.summary.fallback"></textarea>
       </Stack>
      </Card>
      <DiagSpecialist :diag="d" />
    </template>
  </div>
</template>
