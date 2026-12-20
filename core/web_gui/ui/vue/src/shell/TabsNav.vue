<script setup lang="ts">
// The tab bar: the network logo and the tab links (on a narrow screen Diagnostics goes under a "More" menu);
// the active one scrolls into the visible part.
import { computed, inject, onMounted, onUnmounted, ref, watch } from "vue";
import { useNarrow } from "../common/use-narrow.ts";
import { STORE_KEY } from "../core/store.ts";
import { NET_NAME } from "../common/words.ts";
import { CHIP_TITLE, chipLabel } from "../members/members-texts.ts";
import { inAppPage } from "../home/browser/browser-setup.ts";
import { sectionViews, splitTabs, viewTab } from "./nav.ts";
import { SHELL_TAB_MORE, SHELL_TAB_UNSAVED } from "./shell-texts.ts";

const inApp = inAppPage();
const store = inject(STORE_KEY, null);
const views = computed(() => sectionViews(inApp, store?.config?.tunnel?.available === true));
const props = withDefaults(defineProps<{ active?: string; dirty?: boolean; votes?: number }>(), { active: "home", dirty: false, votes: 0 });
const nav = ref<HTMLElement | null>(null);
const moreBox = ref<HTMLElement | null>(null);
const narrow = useNarrow();
const menuOpen = ref(false);

const split = computed(() => (narrow.value ? splitTabs(views.value, inApp) : { main: views.value, more: [] }));
const activeMore = computed(() => split.value.more.find((v) => v.id === props.active));
// A long section name does not fit the narrow button: the label stays "More", the menu marks the active item.
const moreLabel = computed(() => (narrow.value ? SHELL_TAB_MORE : activeMore.value ? activeMore.value.tab : SHELL_TAB_MORE));

function reveal() {
  const tab = nav.value && nav.value.querySelector<HTMLElement>(".tab.active");
  if (tab && tab.scrollIntoView) tab.scrollIntoView({ block: "nearest", inline: "nearest" });
}
watch(() => props.active, () => { menuOpen.value = false; reveal(); }, { flush: "post" });
watch(narrow, () => { menuOpen.value = false; });

function closeOutside(ev: Event): void {
  if (menuOpen.value && !(moreBox.value && ev.target instanceof Node && moreBox.value.contains(ev.target))) menuOpen.value = false;
}
onMounted(() => document.addEventListener("click", closeOutside));
onUnmounted(() => document.removeEventListener("click", closeOutside));

const marked = (id: string): boolean => id === "settings" && props.dirty;
</script>

<template>
  <nav id="tabs" class="side-tabs" ref="nav" role="tablist">
    <div v-if="!inApp && !narrow" class="tabs-brand"><span class="brand-name">{{ NET_NAME }}</span></div>
    <a
      v-for="v in split.main"
      :id="'tab-' + v.id"
      :key="v.id"
      class="tab"
      :class="{ active: active === v.id, 'has-dirty': marked(v.id) }"
      :href="'#' + v.id"
      role="tab"
      :aria-controls="'sec-' + v.id"
      :aria-selected="active === v.id ? 'true' : 'false'"
      :title="marked(v.id) ? SHELL_TAB_UNSAVED : undefined"
    >{{ viewTab(v) }}<span v-if="v.id === 'peers' && votes > 0" class="chip" :aria-label="chipLabel(votes)" :title="CHIP_TITLE">{{ votes }}</span></a>
    <div v-if="split.more.length > 0" ref="moreBox" class="tab-more">
      <button type="button" class="tab tab-more-btn" :class="{ active: !!activeMore }" aria-haspopup="menu" :aria-expanded="menuOpen ? 'true' : 'false'" @click="menuOpen = !menuOpen"><span class="tab-more-text">{{ moreLabel }}</span><span aria-hidden="true">&nbsp;▾</span></button>
      <div v-if="menuOpen" class="tab-menu" role="menu">
        <a v-for="v in split.more" :id="'tab-' + v.id" :key="v.id" class="tab-menu-item" :class="{ active: active === v.id }" :href="'#' + v.id" role="menuitem" :aria-current="active === v.id ? 'page' : undefined" @click="menuOpen = false">{{ v.tab }}</a>
      </div>
    </div>
  </nav>
</template>
