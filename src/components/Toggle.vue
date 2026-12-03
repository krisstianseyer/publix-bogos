<script setup lang="ts">
defineProps<{ modelValue: boolean; label?: string }>();
const emit = defineEmits<{ "update:modelValue": [value: boolean] }>();
</script>

<template>
  <button
    type="button"
    role="switch"
    :aria-checked="modelValue"
    :aria-label="label"
    class="relative h-6 w-11 shrink-0 rounded-full border border-[var(--border)] transition-colors duration-150"
    :style="{ background: modelValue ? 'var(--accent)' : 'var(--hover)' }"
    @click="emit('update:modelValue', !modelValue)"
  >
    <span
      class="absolute top-0.5 h-[18px] w-[18px] rounded-full transition-transform duration-150"
      :style="{
        background: modelValue ? 'var(--accent-contrast)' : '#ffffff',
        transform: modelValue ? 'translateX(20px)' : 'translateX(2px)',
        boxShadow: '0 1px 2px rgba(0,0,0,0.2)',
      }"
    />
  </button>
</template>
