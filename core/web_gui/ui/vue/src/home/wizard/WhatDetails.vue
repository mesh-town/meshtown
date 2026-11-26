<script setup lang="ts">
// A collapsed "Details" line under the tiles of the one question: the longer text of the chosen answer.
import { computed, inject } from "vue";
import { STORE_KEY } from "../../core/store.ts";
import TermText from "./TermText.vue";
import { WHAT_DETAILS_LABEL, WHAT_DETAILS_MORE, WHICH_MODE_URL, whatDetailsText } from "./mode-texts.ts";

const props = defineProps<{ what: "browser" | "proxy" | "tunnel" }>();
const store = inject(STORE_KEY)!;
const text = computed(() => whatDetailsText(props.what, store.state?.socks?.listen));
</script>

<template>
  <details id="what-details" class="what-details">
    <summary>{{ WHAT_DETAILS_LABEL }}</summary>
    <p id="what-details-text"><TermText :text="text" /></p>
    <p><a id="what-details-more" :href="WHICH_MODE_URL" target="_blank" rel="noopener noreferrer">{{ WHAT_DETAILS_MORE }}</a></p>
  </details>
</template>
