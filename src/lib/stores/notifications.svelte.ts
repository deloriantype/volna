export type NotificationKind = 'jam' | 'friend' | 'dm' | 'achievement' | 'update' | 'support';

export interface AppNotification {
  id: string;
  kind: NotificationKind;
  title: string;
  body: string;
  ts: number;
  read: boolean;
  actionLabel?: string;
  actionData?: Record<string, string>;
}

const STORAGE_KEY = 'volna_notifications_v1';
const MAX_ITEMS = 60;

function loadStored(): AppNotification[] {
  if (typeof localStorage === 'undefined') return [];
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return [];
    const arr = JSON.parse(raw);
    return Array.isArray(arr)
      ? arr.filter((i: AppNotification) => i && i.kind !== 'update').slice(0, MAX_ITEMS)
      : [];
  } catch {
    return [];
  }
}

class NotificationsStore {
  items = $state<AppNotification[]>(loadStored());
  panelOpen = $state(false);
  unreadCount = $derived(this.items.filter((i) => !i.read).length);

  private persist() {
    if (typeof localStorage === 'undefined') return;
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(this.items.slice(0, MAX_ITEMS)));
    } catch {}
  }

  push(input: Omit<AppNotification, 'id' | 'ts' | 'read'> & { dedupeKey?: string }) {
    if (input.dedupeKey && this.items.some((x) => x.actionData?.dedupeKey === input.dedupeKey)) {
      return;
    }
    const item: AppNotification = {
      id: `${Date.now()}_${Math.random().toString(36).slice(2, 8)}`,
      kind: input.kind,
      title: input.title,
      body: input.body,
      ts: Date.now(),
      read: false,
      actionLabel: input.actionLabel,
      actionData: input.dedupeKey
        ? { ...(input.actionData || {}), dedupeKey: input.dedupeKey }
        : input.actionData,
    };
    this.items = [item, ...this.items].slice(0, MAX_ITEMS);
    this.persist();
  }

  togglePanel() {
    this.panelOpen = !this.panelOpen;
    if (this.panelOpen) this.markAllRead();
  }

  closePanel() {
    this.panelOpen = false;
  }

  markAllRead() {
    if (this.items.every((i) => i.read)) return;
    this.items = this.items.map((i) => (i.read ? i : { ...i, read: true }));
    this.persist();
  }

  remove(id: string) {
    this.items = this.items.filter((i) => i.id !== id);
    this.persist();
  }

  clearAll() {
    this.items = [];
    this.persist();
  }
}

export const notifications = new NotificationsStore();
