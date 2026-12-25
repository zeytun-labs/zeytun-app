import {
  coreSubscriptionList,
  coreSubscriptionCreate,
  coreSubscriptionUpdate,
  coreSubscriptionRefresh,
  coreSubscriptionRefreshAll,
  coreSubscriptionDeletePreview,
  coreSubscriptionDelete,
  coreSubscriptionDeletePlan,
  coreSubscriptionDeleteUndo,
  coreSubscriptionMarkSummaryRead,
} from "$lib/core/api";
import type {
  SubscriptionSource,
  SubscriptionSettings,
  DeleteSubscriptionInput,
  SubscriptionDeletePreview,
  SubscriptionDeletePlan,
  RefreshResult,
} from "$lib/core/types";
import { profileStore } from "./profile.svelte";

class SubscriptionsStore {
  sources = $state<SubscriptionSource[]>([]);
  loading = $state(false);
  refreshingSourceIds = $state<Record<string, boolean>>({});
  refreshingAll = $state(false);
  error = $state<string | null>(null);
  activeProfileId = $state<string | null>(null);

  #requestGeneration = 0;

  isRefreshing(sourceId: string): boolean {
    return Boolean(this.refreshingSourceIds[sourceId]) || this.refreshingAll;
  }

  async load(profileId?: string): Promise<void> {
    const generation = ++this.#requestGeneration;
    const targetId = profileId ?? profileStore.activeProfileId;
    if (!targetId) {
      this.sources = [];
      this.activeProfileId = null;
      this.loading = false;
      this.error = null;
      return;
    }

    this.activeProfileId = targetId;
    this.loading = true;
    this.error = null;
    try {
      const list = await coreSubscriptionList(targetId);
      // Defensive check against stale profile response
      if (generation === this.#requestGeneration) {
        this.sources = list;
      }
    } catch (e: any) {
      if (generation === this.#requestGeneration) {
        this.error = e?.message ?? String(e);
      }
    } finally {
      if (generation === this.#requestGeneration) {
        this.loading = false;
      }
    }
  }

  async create(settings: SubscriptionSettings, profileId?: string): Promise<SubscriptionSource> {
    const targetId = profileId ?? profileStore.activeProfileId;
    if (!targetId) throw new Error("No active profile");

    const created = await coreSubscriptionCreate(targetId, settings);
    await this.load(targetId);
    return created;
  }

  async update(sourceId: string, settings: SubscriptionSettings, profileId?: string): Promise<SubscriptionSource> {
    const targetId = profileId ?? profileStore.activeProfileId;
    if (!targetId) throw new Error("No active profile");

    const updated = await coreSubscriptionUpdate(targetId, sourceId, settings);
    await this.load(targetId);
    return updated;
  }

  async toggleEnabled(source: SubscriptionSource, profileId?: string): Promise<void> {
    const targetId = profileId ?? profileStore.activeProfileId;
    if (!targetId) throw new Error("No active profile");

    const newSettings: SubscriptionSettings = {
      ...source.settings,
      enabled: !source.settings.enabled,
    };
    await this.update(source.id, newSettings, targetId);
  }

  async refresh(sourceId: string, profileId?: string): Promise<RefreshResult> {
    const targetId = profileId ?? profileStore.activeProfileId;
    if (!targetId) throw new Error("No active profile");

    this.refreshingSourceIds = { ...this.refreshingSourceIds, [sourceId]: true };
    try {
      const result = await coreSubscriptionRefresh(targetId, sourceId);
      return result;
    } finally {
      const next = { ...this.refreshingSourceIds };
      delete next[sourceId];
      this.refreshingSourceIds = next;
      await this.load(targetId);
      await profileStore.refresh();
    }
  }

  async refreshAll(profileId?: string): Promise<RefreshResult[]> {
    const targetId = profileId ?? profileStore.activeProfileId;
    if (!targetId) throw new Error("No active profile");

    this.refreshingAll = true;
    try {
      const results = await coreSubscriptionRefreshAll(targetId);
      return results;
    } finally {
      this.refreshingAll = false;
      await this.load(targetId);
      await profileStore.refresh();
    }
  }

  async deletePreview(sourceId: string, profileId?: string): Promise<SubscriptionDeletePreview> {
    const targetId = profileId ?? profileStore.activeProfileId;
    if (!targetId) throw new Error("No active profile");

    return await coreSubscriptionDeletePreview(targetId, sourceId);
  }

  /** Returns a short-lived token for `undoDelete`. */
  async delete(input: DeleteSubscriptionInput): Promise<string> {
    const { undo_token } = await coreSubscriptionDelete(input);
    await this.load(input.profile_id);
    await profileStore.refresh();
    return undo_token;
  }

  async deletePlan(input: DeleteSubscriptionInput): Promise<SubscriptionDeletePlan> {
    return await coreSubscriptionDeletePlan(input);
  }

  async undoDelete(undoToken: string, profileId: string): Promise<void> {
    await coreSubscriptionDeleteUndo(undoToken);
    await this.load(profileId);
    await profileStore.refresh();
  }

  async markSummaryRead(sourceId: string, profileId?: string): Promise<void> {
    const targetId = profileId ?? profileStore.activeProfileId;
    if (!targetId) return;

    await coreSubscriptionMarkSummaryRead(targetId, sourceId);
    const source = this.sources.find((s) => s.id === sourceId);
    if (source) {
      source.unread_summary = false;
    }
  }
}

export const subscriptionsStore = new SubscriptionsStore();
