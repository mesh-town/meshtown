<script setup lang="ts">
// The card with the form and the table of own shared sites.
import { computed, ref } from "vue";
import type { Store } from "../core/store.ts";
import { netConfig, stateOf } from "../core/slots.ts";
import type { PeerInfo } from "../core/api-types.ts";
import Card from "../common/ui/Card.vue";
import Stack from "../common/ui/Stack.vue";
import SiteForm from "./SiteForm.vue";
import SiteRow from "./SiteRow.vue";
import { configPorts } from "./ports-view.ts";
import { ownSiteItems } from "./sites-view.ts";
import { useSitesActions } from "./use-sites-actions.ts";
import type { PortsSaver } from "./use-ports-save.ts";
import { PORTS_COL_AUDIENCE, PORTS_COL_STATUS } from "./ports-texts.ts";
import { SITES_COL_PORTS, SITES_COL_SITE, SITES_EMPTY_OWN, SITES_HINT_STOP, SITES_HINT_VISIBLE, SITES_MINE_TITLE } from "./sites-texts.ts";

// The card "Sites I share" of one network: the rows, the form, the two hints. The page gives the store and the saver.
const props = defineProps<{ store: Store; slot: string; saver: PortsSaver }>();
const { status, addError, editError, share, edit, stopSharing, clearResult } = useSitesActions(props.store, () => props.slot, props.saver);

const saving = props.saver.saving;
const peers = computed<PeerInfo[]>(() => stateOf(props.store, props.slot)?.peers ?? []);
const items = computed(() => ownSiteItems(stateOf(props.store, props.slot)?.ports?.own_sites, configPorts(netConfig(props.store, props.slot), "sites"), peers.value));
// The name of the site whose editor is open now (one for the whole table).
const editing = ref<string | null>(null);

function startEdit(name: string): void {
  clearResult();
  editing.value = name;
}
</script>

<template>
  <Card :title="SITES_MINE_TITLE">
    <Stack gap="m">
      <div class="table-scroll">
        <table class="data stack" :aria-label="SITES_MINE_TITLE">
          <thead><tr><th>{{ SITES_COL_SITE }}</th><th>{{ SITES_COL_PORTS }}</th><th>{{ PORTS_COL_AUDIENCE }}</th><th>{{ PORTS_COL_STATUS }}</th><th></th></tr></thead>
          <tbody id="sites-own-tbody">
            <tr v-if="!items.length"><td colspan="5" class="hint">{{ SITES_EMPTY_OWN }}</td></tr>
            <SiteRow
              v-for="it in items" :key="it.row.name" :item="it" :peers="peers" :busy="saving" :editing="editing === it.row.name" :edit-error="editError" :save="edit"
              @edit="startEdit(it.row.name)" @cancel="editing = null" @saved="editing = null" @stop="stopSharing(it.row.name)"
            />
          </tbody>
        </table>
      </div>
      <SiteForm :busy="saving" :peers="peers" :share="share" />
      <p id="site-add-error" class="field-error-text" role="alert" :hidden="!addError">{{ addError }}</p>
      <p id="sites-status" class="field-status" :class="status.cls" role="status" :hidden="!status.text">{{ status.text }}</p>
      <p class="hint">{{ SITES_HINT_VISIBLE }}</p>
      <p class="hint">{{ SITES_HINT_STOP }}</p>
    </Stack>
  </Card>
</template>
