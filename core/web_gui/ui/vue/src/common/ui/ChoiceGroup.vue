<script setup lang="ts">
// A group of buttons of which one is picked: tiles with a note, a grid of short names or a plain row.
import { computed } from "vue";

export interface ChoiceOption { id: string; domId: string; label: string; note?: string; warn?: string; data?: Record<string, string> }
type Layout = "row" | "tiles" | "grid";

const props = defineProps<{
  groupId: string;
  labelId?: string;
  label?: string;
  options: ChoiceOption[];
  picked: string | null;
  layout?: Layout;
}>();
defineEmits<{ pick: [id: string] }>();

const shape = computed<Layout>(() => props.layout ?? (props.options.some((o) => o.note) ? "tiles" : "row"));
const groupClass = computed(() => ["ui-choice", `ui-choice--${shape.value}`]);
const buttonClass = computed(() => ["btn", { "btn-sm": shape.value === "grid" }]);
</script>

<template>
  <div :id="groupId" :class="groupClass" role="group" :aria-labelledby="labelId" :aria-label="label">
    <button v-for="o in options" :key="o.id" type="button" :class="buttonClass" :id="o.domId" v-bind="o.data" :aria-pressed="picked === o.id" @click="$emit('pick', o.id)">{{ o.label }}<template v-if="o.note"><br><span class="tile-note">{{ o.note }}</span><template v-if="o.warn"><br><span class="tile-warn">{{ o.warn }}</span></template></template></button>
  </div>
</template>
