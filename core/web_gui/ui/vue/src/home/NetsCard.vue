<script setup lang="ts">
// The network tiles of "Home" with two or more networks: each tile is one link (the network's ring, its name, a hint) to that network's members tab. The last tile leads to the "+" tab of Towns.
import { inject } from "vue";
import { STORE_KEY } from "../core/store.ts";
import { peersHash } from "../shell/nav.ts";
import { ADD_NET_LINK } from "./add-net-texts.ts";
import { NETS_CARD_TITLE } from "./nets-texts.ts";
import RingMark from "./ring/RingMark.vue";
import { useRingSize } from "./ring/ring-view.ts";
import { useHomeContext } from "./use-home.ts";
import Card from "../common/ui/Card.vue";

const { netRows } = useHomeContext(inject(STORE_KEY)!);
const dims = useRingSize();
</script>

<template>
  <Card class="card-full" id="home-nets" title-id="home-nets-title" :title="NETS_CARD_TITLE">
    <div class="home-nets-grid">
    <a v-for="row in netRows" :key="row.slot" class="home-net-row" :href="peersHash(row.slot)" :data-slot="row.slot">
      <RingMark :members="row.ring.members" :size="dims.size" :thickness="dims.thickness" :center="row.ring.center" />
      <strong class="net-row-title">{{ row.title }}</strong>
      <span v-if="row.hint" class="hint net-row-summary">{{ row.hint }}</span>
    </a>
    <a class="home-net-row home-net-add" id="home-nets-add" :href="peersHash('add')">
      <span class="home-net-plus" :style="{ width: `${dims.size}px`, height: `${dims.size}px` }" aria-hidden="true">+</span>
      <span class="net-row-title">{{ ADD_NET_LINK }}</span>
    </a>
    </div>
  </Card>
</template>
