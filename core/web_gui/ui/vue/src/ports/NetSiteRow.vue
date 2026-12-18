<script setup lang="ts">
// One row of the table of sites that other members share.
import { computed } from "vue";
import type { NetSite } from "../core/api-types.ts";
import { nodeLabel } from "./ports-view.ts";
import { portsLine } from "./sites-view.ts";
import { netSiteKey, refusalText } from "./net-sites-view.ts";
import { PORTS_OFFLINE } from "./ports-texts.ts";
import { SITES_COL_MEMBER, SITES_COL_PORTS, SITES_COL_SITE, SITES_GONE, SITES_NO_PORTS, SITES_STOP_USING, SITES_USE, SITES_USED_NOTE } from "./sites-texts.ts";

// A row of "Sites shared with you". `town` is the warning of a name used in two towns ("" — none), `error` the refusal of the node,
// `note` the text after "Use", shown while the name is used. A record that is gone (`shared` false) stays while the name is used, so the user can stop using it.
const props = defineProps<{ row: NetSite; busy: boolean; error: string; note: string; town: string }>();
const emit = defineEmits<{ (e: "use"): void; (e: "stop"): void }>();
const key = computed(() => netSiteKey(props.row));
const gone = computed(() => props.row.used && !props.row.shared);
const reason = computed(() => refusalText(props.row.last_error));
</script>

<template>
  <tr :data-site-net-row="key">
    <td :data-label="SITES_COL_SITE">
      <span class="mono">{{ row.name }}</span>
      <div v-if="gone" class="hint" data-site-gone>{{ SITES_GONE }}</div>
      <div v-if="row.used && !gone" class="hint" data-site-used-note>{{ SITES_USED_NOTE }}</div>
      <div v-if="town" class="field-error-text" data-site-two-towns>{{ town }}</div>
      <div v-if="note && row.used" class="hint" data-site-note>{{ note }}</div>
      <div v-if="reason" class="hint" data-site-reason>{{ reason }}</div>
      <div v-if="error" class="field-error-text" role="alert" data-site-error>{{ error }}</div>
    </td>
    <td :data-label="SITES_COL_PORTS" class="mono">{{ row.ports.length ? portsLine(row.ports) : SITES_NO_PORTS }}</td>
    <td :data-label="SITES_COL_MEMBER" :title="row.node">{{ nodeLabel(row) }} <span v-if="!row.online" class="badge">{{ PORTS_OFFLINE }}</span></td>
    <td>
      <button v-if="row.used" type="button" class="btn btn-sm" :data-site-stop-using="key" :disabled="busy" @click="emit('stop')">{{ SITES_STOP_USING }}</button>
      <button v-else-if="row.shared" type="button" class="btn btn-sm" :data-site-use="key" :disabled="busy" @click="emit('use')">{{ SITES_USE }}</button>
    </td>
  </tr>
</template>
