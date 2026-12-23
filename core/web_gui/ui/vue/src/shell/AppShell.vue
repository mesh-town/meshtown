<script setup lang="ts">
// The page skeleton: the connection and identity strips, tabs, the header with the status line, seven sections.
// All sections are mounted at once, visibility is `hidden`; the "section → component" dictionary is here
// (`nav.ts` does not import `.vue`: it is loaded by the node project without the vue plugin).
import { computed, inject } from "vue";
import type { Component } from "vue";
import { STORE_KEY } from "../core/store.ts";
import type { Store } from "../core/store.ts";
import AboutSection from "../about/AboutSection.vue";
import AppsSection from "../apps/AppsSection.vue";
import DomainsSection from "../domains/DomainsSection.vue";
import HomeSection from "../home/HomeSection.vue";
import DiagnosticsSection from "../diagnostics/DiagnosticsSection.vue";
import PeersSection from "../peers/PeersSection.vue";
import LoginScreen from "../login/LoginScreen.vue";
import SetupScreen from "../login/SetupScreen.vue";
import { totalVotes, votesTarget } from "../peers/net-votes.ts";
import { useAuth } from "../login/use-auth.ts";
import SettingsSection from "../settings/SettingsSection.vue";
import AccessBanner from "./AccessBanner.vue";
import NoticeBanner from "./NoticeBanner.vue";
import ConnStrip from "./ConnStrip.vue";
import IdentityStrip from "./IdentityStrip.vue";
import TabsNav from "./TabsNav.vue";
import TopBar from "./TopBar.vue";
import OverloadStrip from "./OverloadStrip.vue";
import { inAppPage } from "../home/browser/browser-setup.ts";
import { useCompactHead } from "../peers/compact-head.ts";
import { sectionViews, viewTitle } from "./nav.ts";
import type { SectionId } from "./nav.ts";
import { useFavicon } from "./use-favicon.ts";
import { vpnRefusal } from "../home/vpn-refused.ts";
import { SHELL_NO_STORE } from "./shell-texts.ts";
import { useShell } from "./use-shell.ts";
import { useGallery } from "./use-gallery.ts";
import UiGallery from "../common/ui/UiGallery.vue";

const views = computed(() => sectionViews(inAppPage(), store.config?.tunnel?.available === true));
const VIEWS: Record<SectionId, Component> = {
  home: HomeSection,
  apps: AppsSection,
  peers: PeersSection,
  domains: DomainsSection,
  network: DiagnosticsSection,
  settings: SettingsSection,
  about: AboutSection,
};

const injected = inject(STORE_KEY);
if (!injected) throw new Error(SHELL_NO_STORE);
const store: Store = injected;
// The Towns tab drops its title on a narrow screen with a single town.
const compactTowns = useCompactHead(store);
const { conn, status, strip, identity, ready, applyToken, reloadConfig, resume } = useShell(store);
useFavicon(store);
// A refused administrator prompt turns the wish off on every tab, not only where the power block is.
vpnRefusal(store);
const gallery = useGallery();
// Join requests waiting for this admin to let them in, summed over the networks.
const votes = computed(() => totalVotes(store));
const votesHref = computed(() => votesTarget(store));
const { screen, hasSession, noPassword, loggedIn, passwordSet } = useAuth(conn);

function onLoggedIn(): void {
  loggedIn();
  resume();
}
</script>

<template>
  <div class="shell" :data-ready="ready ? 'true' : null">
    <ConnStrip :strip="screen === 'app' ? strip : null" :has-session="hasSession" @apply-token="applyToken" @reload="reloadConfig" />
    <LoginScreen v-if="screen === 'login'" :no-password="noPassword" @done="onLoggedIn" />
    <SetupScreen v-else-if="screen === 'setup'" @done="passwordSet" />
    <IdentityStrip v-if="screen === 'app'" :identity="identity" />
    <div v-if="screen === 'app'" class="layout">
      <TabsNav :active="store.activeSection" :dirty="store.settingsDirty" :votes="votes" />
      <div class="content-col">
        <TopBar :status="status" :votes="votes" :href="votesHref" />
        <OverloadStrip />
        <main class="page">
          <AccessBanner />
          <NoticeBanner v-if="store.activeSection === 'home' || store.activeSection === 'peers'" />
          <section
            v-for="v in views"
            :id="'sec-' + v.id"
            :key="v.id"
            class="tab-panel"
            role="tabpanel"
            :aria-labelledby="'tab-' + v.id"
            :hidden="gallery || store.activeSection !== v.id"
          >
            <h2 v-if="v.title && !(v.id === 'peers' && compactTowns)" class="tab-title">{{ viewTitle(v) }}</h2>
            <component :is="VIEWS[v.id]" />
          </section>
          <UiGallery v-if="gallery" />
        </main>
      </div>
    </div>
  </div>
</template>
