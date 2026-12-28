import { File, Paths } from 'expo-file-system';
import { useSyncExternalStore } from 'react';

import Eagle, { type Computer, type PointerMode, type Quality } from '../../modules/eagle';

export type Saved = {
  hosts: string[];
  computers: Computer[];
  names: Record<string, string>;
  quality: Quality;
  audio: boolean;
  mode: PointerMode;
};

const file = new File(Paths.document, 'eagle.json');
const empty: Saved = { hosts: [], computers: [], names: {}, quality: 'auto', audio: true, mode: 'trackpad' };

let saved = load();
const listeners = new Set<() => void>();
Eagle.shareWithWatch(named(saved));

function load(): Saved {
  try {
    return file.exists ? { ...empty, ...JSON.parse(file.textSync()) } : empty;
  } catch (error) {
    console.warn('Starting with new settings', error);
    return empty;
  }
}

export function get(): Saved {
  return saved;
}

export function update(change: Partial<Saved>) {
  saved = { ...saved, ...change };
  listeners.forEach((listener) => listener());
  if (change.computers || change.names) Eagle.shareWithWatch(named(saved));
  try {
    if (!file.exists) file.create();
    file.writeSync(JSON.stringify(saved));
  } catch (error) {
    console.warn('Could not save the settings', error);
  }
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

export function useSaved(): Saved {
  return useSyncExternalStore(subscribe, get);
}

export function merge(found: Computer[]) {
  const byId = new Map([...saved.computers, ...found].map((c) => [c.id, c]));
  update({ computers: [...byId.values()] });
}

export function named({ computers, names }: Saved): Computer[] {
  return computers.map((c) => ({ ...c, name: names[c.id] ?? c.name })).sort((a, b) => a.name.localeCompare(b.name));
}

export function rename(id: string, name: string) {
  const names = { ...saved.names };
  if (name) names[id] = name;
  else delete names[id];
  update({ names });
}
