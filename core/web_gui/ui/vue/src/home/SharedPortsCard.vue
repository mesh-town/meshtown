<script setup lang="ts">
// "Shared ports" on Home: how many ports members share with this computer and how many it shares, and a link to
// Towns → Shared ports. One town only: with several towns the counts would need a town name.
import { computed, inject } from "vue";
import { STORE_KEY } from "../core/store.ts";
import { peersHash } from "../shell/nav.ts";
import Card from "../common/ui/Card.vue";
import { HOME_PORTS_EMPTY, HOME_PORTS_OPEN, HOME_PORTS_TITLE, homePortsLine } from "./home-card-texts.ts";

const store = inject(STORE_KEY)!;
const shared = computed(() => store.state?.ports?.network?.length ?? 0);
const mine = computed(() => store.state?.ports?.published?.length ?? 0);
const href = computed(() => peersHash(store.lead, "services"));
</script>

<template>
  <Card id="home-ports" title-id="home-ports-title" :title="HOME_PORTS_TITLE">
    <p id="home-ports-line" class="hint">{{ shared + mine === 0 ? HOME_PORTS_EMPTY : homePortsLine(shared, mine) }}</p>
    <a id="home-ports-open" class="btn" :href="href">{{ HOME_PORTS_OPEN }}</a>
  </Card>
</template>
