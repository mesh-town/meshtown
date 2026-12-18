<script setup lang="ts">
// The table of sites that other members share, with "Use" and "Stop" buttons.
import { computed, ref } from "vue";
import type { Store } from "../core/store.ts";
import Card from "../common/ui/Card.vue";
import Stack from "../common/ui/Stack.vue";
import ConfirmDialog from "../members/ConfirmDialog.vue";
import type { DialogSpec } from "../members/dialog-specs.ts";
import NetSiteRow from "./NetSiteRow.vue";
import { netSiteItems, netSiteKey, twoTownsText } from "./net-sites-view.ts";
import { useNetSites } from "./use-net-sites.ts";
import type { PortsSaver } from "./use-ports-save.ts";
import { SITES_COL_MEMBER, SITES_COL_PORTS, SITES_COL_SITE, SITES_EMPTY_NET, SITES_NET_TITLE } from "./sites-texts.ts";

// The card "Sites shared with you" of one network. It stays in the phone app: "Use" and "Stop using" are the only buttons.
const props = defineProps<{ store: Store; slot: string; saver: PortsSaver }>();
const { errors, notes, use, stopUsing } = useNetSites(props.store, () => props.slot, props.saver);
const saving = props.saver.saving;

const items = computed(() => netSiteItems(props.store, props.slot));
const dialog = ref<InstanceType<typeof ConfirmDialog> | null>(null);
const ask = (spec: DialogSpec): Promise<boolean> => (dialog.value ? dialog.value.ask(spec) : Promise.resolve(false));
</script>

<template>
  <Card :title="SITES_NET_TITLE">
    <Stack gap="m">
      <div class="table-scroll">
        <table class="data stack" :aria-label="SITES_NET_TITLE">
          <thead><tr><th>{{ SITES_COL_SITE }}</th><th>{{ SITES_COL_PORTS }}</th><th>{{ SITES_COL_MEMBER }}</th><th></th></tr></thead>
          <tbody id="sites-net-tbody">
            <tr v-if="!items.length"><td colspan="4" class="hint">{{ SITES_EMPTY_NET }}</td></tr>
            <NetSiteRow
              v-for="it in items" :key="netSiteKey(it.row)" :row="it.row" :busy="saving" :error="errors[netSiteKey(it.row)] ?? ''" :note="notes[netSiteKey(it.row)] ?? ''"
              :town="twoTownsText(store, slot, it.row)" @use="use(it.row, ask)" @stop="stopUsing(it.row)"
            />
          </tbody>
        </table>
      </div>
    </Stack>
    <ConfirmDialog ref="dialog" />
  </Card>
</template>
