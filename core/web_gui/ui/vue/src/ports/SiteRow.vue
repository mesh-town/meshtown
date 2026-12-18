<script setup lang="ts">
// One row of the table of own shared sites, with edit and stop buttons.
import type { PeerInfo } from "../core/api-types.ts";
import SiteEditRow from "./SiteEditRow.vue";
import { PORTS_COL_AUDIENCE, PORTS_COL_STATUS, PORTS_EDIT, PORTS_UNPUBLISH } from "./ports-texts.ts";
import { portsLine, siteStateText } from "./sites-view.ts";
import type { OwnSiteItem, SiteInput } from "./sites-view.ts";
import { SITES_COL_PORTS, SITES_COL_SITE } from "./sites-texts.ts";

// A row of "Sites I share"; while `editing`, the editor is expanded under it.
defineProps<{ item: OwnSiteItem; peers: PeerInfo[]; busy: boolean; editing: boolean; editError: string; save: (input: SiteInput) => Promise<boolean> }>();
const emit = defineEmits<{ (e: "edit"): void; (e: "cancel"): void; (e: "saved"): void; (e: "stop"): void }>();
</script>

<template>
  <tr :data-site-row="item.row.name">
    <td :data-label="SITES_COL_SITE" class="mono">{{ item.row.name }}</td>
    <td :data-label="SITES_COL_PORTS" class="mono">{{ portsLine(item.row.ports) }}</td>
    <td :data-label="PORTS_COL_AUDIENCE">{{ item.audience }}</td>
    <td :data-label="PORTS_COL_STATUS">{{ siteStateText(item.row.state) }}</td>
    <td>
      <button type="button" class="btn btn-sm" :data-site-edit="item.row.name" :disabled="busy" @click="emit('edit')">{{ PORTS_EDIT }}</button>
      <button type="button" class="btn btn-sm" :data-site-stop="item.row.name" :disabled="busy" @click="emit('stop')">{{ PORTS_UNPUBLISH }}</button>
    </td>
  </tr>
  <SiteEditRow v-if="editing" :name="item.row.name" :ports="item.row.ports" :entry="item.entry" :peers="peers" :busy="busy" :error="editError" :save="save" @cancel="emit('cancel')" @saved="emit('saved')" />
</template>
