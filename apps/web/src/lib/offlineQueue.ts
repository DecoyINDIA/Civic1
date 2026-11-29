import type { Civic1ApiClient } from "@civic1/contracts/generated/client";
import type { Visibility } from "@civic1/contracts/generated/types";
import { formatApiError } from "@/lib/apiClient";

const DB_NAME = "civic1_offline_v1";
const DB_VERSION = 1;
const STORE_NAME = "drafts";

export type DraftSyncStatus = "draft" | "pending_sync" | "sync_error";

export interface DraftEvidence {
  filename: string;
  mime_type: string;
  content_base64: string;
}

export interface OfflineDraft {
  localId: string;
  title: string;
  description: string;
  latitude: number;
  longitude: number;
  zoneLabel: string;
  addressHint: string;
  visibility: Visibility;
  category_id: string;
  authority_name: string;
  capability_level: string;
  redacted_preview: string;
  syncStatus: DraftSyncStatus;
  syncError?: string | null;
  evidence?: DraftEvidence | null;
  created_at: string;
  updated_at: string;
}

function notifyDraftsChanged(): void {
  if (typeof window !== "undefined") {
    window.dispatchEvent(new Event("civic1-drafts-changed"));
  }
}

function openDb(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    if (typeof window === "undefined" || !("indexedDB" in window)) {
      reject(new Error("IndexedDB unavailable"));
      return;
    }
    const req = window.indexedDB.open(DB_NAME, DB_VERSION);
    req.onupgradeneeded = () => {
      const db = req.result;
      if (!db.objectStoreNames.contains(STORE_NAME)) {
        db.createObjectStore(STORE_NAME, { keyPath: "localId" });
      }
    };
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error || new Error("Failed to open IndexedDB"));
  });
}

export async function listOfflineDrafts(): Promise<OfflineDraft[]> {
  if (typeof window === "undefined" || !("indexedDB" in window)) return [];
  try {
    const db = await openDb();
    return await new Promise((resolve, reject) => {
      const tx = db.transaction(STORE_NAME, "readonly");
      const store = tx.objectStore(STORE_NAME);
      const req = store.getAll();
      req.onsuccess = () => {
        const items = (req.result as OfflineDraft[]) || [];
        items.sort((a, b) => b.updated_at.localeCompare(a.updated_at));
        resolve(items);
      };
      req.onerror = () => reject(req.error);
      tx.oncomplete = () => db.close();
    });
  } catch {
    return [];
  }
}

export async function saveOfflineDraft(draft: OfflineDraft): Promise<void> {
  const db = await openDb();
  await new Promise<void>((resolve, reject) => {
    const tx = db.transaction(STORE_NAME, "readwrite");
    const store = tx.objectStore(STORE_NAME);
    const req = store.put(draft);
    req.onsuccess = () => resolve();
    req.onerror = () => reject(req.error);
    tx.oncomplete = () => db.close();
  });
  notifyDraftsChanged();
}

export async function updateOfflineDraft(
  localId: string,
  patch: Partial<OfflineDraft>,
): Promise<void> {
  const existing = (await listOfflineDrafts()).find((d) => d.localId === localId);
  if (!existing) return;
  await saveOfflineDraft({
    ...existing,
    ...patch,
    updated_at: new Date().toISOString(),
  });
}

export async function deleteOfflineDraft(localId: string): Promise<void> {
  if (typeof window === "undefined" || !("indexedDB" in window)) return;
  const db = await openDb();
  await new Promise<void>((resolve, reject) => {
    const tx = db.transaction(STORE_NAME, "readwrite");
    const store = tx.objectStore(STORE_NAME);
    const req = store.delete(localId);
    req.onsuccess = () => resolve();
    req.onerror = () => reject(req.error);
    tx.oncomplete = () => db.close();
  });
  notifyDraftsChanged();
}

export async function clearOfflineDrafts(): Promise<void> {
  if (typeof window === "undefined" || !("indexedDB" in window)) return;
  const db = await openDb();
  await new Promise<void>((resolve, reject) => {
    const tx = db.transaction(STORE_NAME, "readwrite");
    const store = tx.objectStore(STORE_NAME);
    const req = store.clear();
    req.onsuccess = () => resolve();
    req.onerror = () => reject(req.error);
    tx.oncomplete = () => db.close();
  });
  notifyDraftsChanged();
}

export interface SyncResult {
  syncedCount: number;
  failedCount: number;
  errors: string[];
}

export async function syncPendingDrafts(client: Civic1ApiClient): Promise<SyncResult> {
  const drafts = await listOfflineDrafts();
  const pending = drafts.filter(
    (d) => d.syncStatus === "pending_sync" || d.syncStatus === "sync_error",
  );
  let syncedCount = 0;
  let failedCount = 0;
  const errors: string[] = [];

  for (const draft of pending) {
    try {
      const created = await client.createGrievance(
        {
          title: draft.title,
          description: draft.description,
          latitude: draft.latitude,
          longitude: draft.longitude,
          visibility: draft.visibility,
          address_hint: draft.addressHint || draft.zoneLabel,
        },
        { "Idempotency-Key": `create-${draft.localId}` },
      );

      if (draft.evidence) {
        await client.uploadEvidence(created.id, draft.evidence);
      }

      await client.confirmSubmit(created.id, {
        "Idempotency-Key": `confirm-${draft.localId}`,
      });

      await deleteOfflineDraft(draft.localId);
      syncedCount += 1;
    } catch (err) {
      failedCount += 1;
      const msg = formatApiError(err);
      errors.push(`${draft.title}: ${msg}`);
      await updateOfflineDraft(draft.localId, {
        syncStatus: "sync_error",
        syncError: msg,
      });
    }
  }

  return { syncedCount, failedCount, errors };
}
