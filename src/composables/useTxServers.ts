import { ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import type { TxServer, TxServerList } from "../lib/txServers";

// Module-level so Settings and the profile dialog share one fetch.
const servers = ref<TxServer[]>([]);
const source = ref<TxServerList["source"] | null>(null);
const loading = ref(false);
let started = false;

async function load(refresh: boolean) {
  loading.value = true;
  try {
    const list = await invoke<TxServerList>("list_tx_servers", { refresh });
    servers.value = list.servers;
    source.value = list.source;
  } catch (e) {
    // Never block the form: an empty list degrades to a plain text input.
    console.error("Failed to load terminology server registry:", e);
  } finally {
    loading.value = false;
  }
}

export function useTxServers() {
  if (!started) {
    started = true;
    void load(false);
  }
  return { servers, source, loading, refresh: () => load(true) };
}

/** Test-only: forget loaded state so the next call refetches. */
export function resetTxServers() {
  started = false;
  servers.value = [];
  source.value = null;
}
