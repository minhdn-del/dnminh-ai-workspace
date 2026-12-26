import { useEffect, useMemo, useRef, useState } from 'react';
import { useCodexAccountStore } from '../../stores/useCodexAccountStore';
import { updateCodexLocalAccessImageGenerationModelCatalog } from '../../services/codexLocalAccessService';
import type { CodexLocalAccessState } from '../../types/codexLocalAccess';
import { DEFAULT_CODEX_IMAGE_MODELS, discoverImageModels } from '../../utils/codexImageAccounts';

type Snapshot = { models: string[]; deleted: string[]; updatedAt: number; hydrated: boolean };
let shared: Snapshot | null = null;
const listeners = new Set<(snapshot: Snapshot) => void>();
let catalogQueue: Promise<unknown> = Promise.resolve();
let discoveryFlight: { ids: Set<string>; promise: Promise<CodexLocalAccessState> } | null = null;
function publish(snapshot: Snapshot) { shared = snapshot; listeners.forEach((listener) => listener(snapshot)); }
function fromState(state: CodexLocalAccessState) {
  const collection = state.collection;
  if (!collection?.imageGenerationModels || !collection.imageGenerationDeletedModels) return;
  // Calls run one after another and each answer is the backend's full state; an empty list replaces old marks too.
  publish({ models: collection.imageGenerationModels, deleted: collection.imageGenerationDeletedModels, updatedAt: collection.updatedAt, hydrated: true });
}
function requestCatalog(discovered?: string[], add?: string, remove?: string): Promise<CodexLocalAccessState> {
  let expired = false;
  let timer: ReturnType<typeof setTimeout>;
  const timeout = new Error('codex.localAccess.imageGenerationModel.syncFailed');
  const deadline = new Promise<never>((_, reject) => {
    timer = setTimeout(() => { expired = true; reject(timeout); }, 10000);
  });
  const queued = catalogQueue.then(() => {
    // Waiting in the queue counts towards the deadline; an operation already reported as timed out must not start.
    if (expired) throw timeout;
    // The deadline lies inside the queue and frees it; a late answer no longer publishes an old state.
    return Promise.race([updateCodexLocalAccessImageGenerationModelCatalog(discovered, add, remove), deadline]);
  }).then((state) => { fromState(state); return state; });
  const request = Promise.race([queued, deadline]).finally(() => clearTimeout(timer));
  catalogQueue = request.catch(() => {});
  return request;
}
function syncModels(ids: string[]): Promise<CodexLocalAccessState> {
  if (discoveryFlight) {
    if (ids.every((id) => discoveryFlight!.ids.has(id))) return discoveryFlight.promise;
    return discoveryFlight.promise.then(() => syncModels(ids));
  }
  const promise = requestCatalog(ids);
  const flight = { ids: new Set(ids), promise };
  discoveryFlight = flight;
  void promise.finally(() => { if (discoveryFlight === flight) discoveryFlight = null; }).catch(() => {});
  return promise;
}
/**
 * All entries share one background request and the catalog of the server. An account refresh only adds models;
 * the server decides about deleted and restored ones.
 */
export function useCodexImageModelCatalog(selectedModel?: string, persistedModels?: string[], persistedDeleted?: string[], updatedAt?: number, enabled = true) {
  const accounts = useCodexAccountStore((state) => state.accounts);
  const [snapshot, setSnapshot] = useState<Snapshot>(() => shared ?? {
    models: persistedModels && persistedDeleted ? persistedModels : [selectedModel || DEFAULT_CODEX_IMAGE_MODELS[0]],
    deleted: persistedDeleted ?? [], updatedAt: updatedAt ?? 0, hydrated: Boolean(persistedModels && persistedDeleted),
  });
  const [syncError, setSyncError] = useState('');
  const [attempt, setAttempt] = useState(0);
  const hydratedAttempt = useRef(-1);
  useEffect(() => {
    if (!enabled) return;
    listeners.add(setSnapshot);
    if (shared) setSnapshot(shared);
    return () => { listeners.delete(setSnapshot); };
  }, [enabled]);
  useEffect(() => {
    if (enabled && persistedModels && persistedDeleted && (!shared || (updatedAt !== undefined && updatedAt > shared.updatedAt))) {
      publish({ models: persistedModels, deleted: persistedDeleted, updatedAt: updatedAt ?? 0, hydrated: true });
    }
  }, [persistedModels, persistedDeleted, updatedAt, enabled]);
  const discovered = useMemo(() => enabled ? discoverImageModels(accounts) : [], [accounts, enabled]);
  const pending = discovered.filter((id) => !snapshot.models.includes(id) && !snapshot.deleted.includes(id));
  const discoveryKey = JSON.stringify(pending);
  useEffect(() => {
    if (!enabled || (!pending.length && hydratedAttempt.current === attempt)) return;
    hydratedAttempt.current = attempt;
    let active = true;
    setSyncError('');
    // Read back on every mount to restore saved deletion marks, even if all models are cached.
    void syncModels(pending).catch((cause) => { if (active) setSyncError(String(cause).replace(/^Error:\s*/, '')); });
    return () => { active = false; };
    // The catalog key prevents writes for a mere account refresh; the first pending=[] is one background read.
  }, [discoveryKey, attempt, enabled]);
  const update = async (addModel?: string, removeModel?: string) => {
    await requestCatalog(undefined, addModel, removeModel);
  };
  return { models: snapshot.models.filter((id) => !snapshot.deleted.includes(id)), deleted: snapshot.deleted, ready: enabled && snapshot.hydrated, syncError, retry: () => setAttempt((value) => value + 1), update };
}
