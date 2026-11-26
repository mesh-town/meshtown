<script setup lang="ts">
// One question of the setup wizard answered by pressing one of a few buttons.
defineProps<{ groupId: string; labelId: string; options: { id: string; domId: string; label: string; note?: string }[]; picked: string | null }>();
defineEmits<{ pick: [id: string] }>();
</script>

<template>
  <div :id="groupId" class="choice-seg" role="group" :aria-labelledby="labelId">
    <button v-for="o in options" :key="o.id" type="button" class="btn" :id="o.domId" :aria-pressed="picked === o.id" @click="$emit('pick', o.id)">{{ o.label }}<template v-if="o.note"><br><span class="tile-note">{{ o.note }}</span></template></button>
  </div>
</template>
