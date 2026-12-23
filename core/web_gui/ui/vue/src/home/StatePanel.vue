<script setup lang="ts">
// The "how sites open right now" panel: the text and buttons come from `panel` (`statePanel`).
import { HOME_PANEL_ARIA, HOME_PANEL_DIRECT, HOME_PANEL_JOIN, HOME_PANEL_PICK_OTHER, HOME_PANEL_VPN_CANCEL, HOME_PANEL_VPN_ON, HOME_PANEL_VPN_RETRY } from "./home-card-texts.ts";
import { HOME_RING_RELAYING } from "./home-flow-texts.ts";
import type { StatePanelView } from "./home-view.ts";
import RingMark from "./ring/RingMark.vue";
import { useRingSize } from "./ring/ring-view.ts";
import type { RingView } from "./ring/ring-view.ts";

defineProps<{ panel: StatePanelView | null; ring?: RingView | null }>();
const dims = useRingSize();
defineEmits<{ (e: "pick-other"): void; (e: "direct"): void; (e: "vpn-on"): void; (e: "vpn-cancel"): void; (e: "join"): void }>();
</script>

<template>
  <div v-if="panel" class="card state-panel" :class="ring ? ['with-ring', 'ring-level-' + panel.level] : null" role="region" :aria-label="HOME_PANEL_ARIA">
    <span v-if="panel.busy" class="spinner state-spinner" aria-hidden="true"></span>
    <RingMark v-else-if="ring" :members="ring.members" :size="dims.size" :thickness="dims.thickness" :center="ring.center" />
    <span v-else class="state-dot" :class="panel.level" aria-hidden="true"></span>
    <div>
      <div class="state-main" id="route-state">{{ panel.main }}</div>
      <div v-if="panel.sub" class="state-sub">{{ panel.sub }}</div>
      <div v-if="panel.hint" class="state-sub state-hint">{{ panel.hint }}</div>
      <ul v-if="ring && (ring.legend.length || ring.relaying)" class="ring-legend">
        <li v-for="item in ring.legend" :key="item.role + item.relayed" :class="['ring-legend-' + item.role, { 'ring-legend-relayed': item.relayed, 'ring-legend-busy': item.busy }]">{{ item.text }}</li>
        <li v-if="ring.relaying" class="ring-legend-relaying">{{ HOME_RING_RELAYING }}</li>
      </ul>
      <div v-if="panel.actions.length" class="btn-row">
        <button v-if="panel.actions.includes('pick-other')" type="button" class="btn" @click="$emit('pick-other')">{{ HOME_PANEL_PICK_OTHER }}</button>
        <button v-if="panel.actions.includes('vpn-on')" type="button" class="btn btn-primary" id="state-vpn-on" @click="$emit('vpn-on')">{{ panel.level === "red" ? HOME_PANEL_VPN_RETRY : HOME_PANEL_VPN_ON }}</button>
        <button v-if="panel.actions.includes('vpn-cancel')" type="button" class="btn" id="state-vpn-cancel" @click="$emit('vpn-cancel')">{{ HOME_PANEL_VPN_CANCEL }}</button>
        <button v-if="panel.actions.includes('join')" type="button" class="btn btn-primary" id="state-join" @click="$emit('join')">{{ HOME_PANEL_JOIN }}</button>
        <button v-if="panel.actions.includes('direct')" type="button" class="btn" @click="$emit('direct')">{{ HOME_PANEL_DIRECT }}</button>
      </div>
    </div>
  </div>
</template>
