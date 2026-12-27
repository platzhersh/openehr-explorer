<!-- The same "no server" state on every view that needs one. -->
<script setup lang="ts">
import { useServerStore } from "../stores/server";
import EmptyState from "./EmptyState.vue";

defineProps<{
  /** What picking a server leads to, e.g. "to see its EHRs." */
  purpose: string;
}>();

const serverStore = useServerStore();
</script>

<template>
  <EmptyState
    :title="serverStore.profiles.length ? 'No server selected' : 'No servers yet'"
    :description="`${serverStore.profiles.length ? 'Choose' : 'Add'} a server ${purpose}`"
  >
    <template #actions>
      <router-link
        class="btn btn-primary"
        :to="serverStore.profiles.length ? '/servers' : { path: '/servers', query: { new: '1' } }"
      >
        {{ serverStore.profiles.length ? "Choose server" : "Add server" }}
      </router-link>
    </template>
  </EmptyState>
</template>
