import { useEvent } from 'expo';
import { useFocusEffect } from 'expo-router';
import { useCallback, useMemo, useState } from 'react';
import { AppState } from 'react-native';

import Eagle from '../../modules/eagle';
import { showFailure } from '../lib/dialogs';
import { t } from '../lib/i18n';
import { forget, get, merge, named, update, useSaved } from '../lib/store';

export type Search = 'running' | 'foundNothing' | 'tailscaleIsOff' | 'done';

const TAILSCALE_OFF = 'ERR_TAILSCALE_OFF';

function whoToAsk(): string[] {
  const { computers, hosts } = get();
  const online = computers.filter((c) => c.online).map((c) => c.address);
  return [...new Set([...online, ...hosts, ...computers.map((c) => c.address)])];
}

async function forgetRemoved() {
  const { computers } = get();
  const remaining = await Eagle.inTailnet(computers).catch(() => null);
  if (remaining) forget(new Set(computers.map((c) => c.id).filter((id) => !remaining.includes(id))));
}

async function refresh(): Promise<boolean> {
  await forgetRemoved();
  for (const host of whoToAsk()) {
    const found = await Eagle.computers(host).catch(() => null);
    if (found) {
      merge(found);
      return true;
    }
  }
  update({ computers: get().computers.map((c) => ({ ...c, online: false })) });
  return false;
}

export function useComputers() {
  const saved = useSaved();
  const computers = useMemo(() => named(saved), [saved]);
  const { progress } = useEvent(Eagle, 'onSearch', { progress: 0 });
  const [search, setSearch] = useState<Search>(() => (get().computers.length > 0 ? 'done' : 'running'));
  const [isAdding, setAdding] = useState(false);
  const [hasAnswer, setAnswer] = useState(true);

  const lookForAll = useCallback(async () => {
    setSearch('running');
    try {
      await forgetRemoved();
      const found = await Eagle.search();
      if (!found) return;
      merge(found);
      setAnswer(found.length > 0);
      setSearch(found.length > 0 ? 'done' : 'foundNothing');
    } catch (error) {
      const isOff = (error as { code?: string }).code === TAILSCALE_OFF;
      setSearch(isOff ? 'tailscaleIsOff' : 'foundNothing');
    }
  }, []);

  const reload = useCallback(async () => {
    setAnswer(await refresh());
    if (get().computers.length === 0) await lookForAll();
  }, [lookForAll]);

  const add = useCallback(async (text: string) => {
    const host = text.trim();
    if (!host) return;
    setAdding(true);
    try {
      const found = await Eagle.computers(host);
      update({ hosts: [...new Set([...get().hosts, host])] });
      merge(found);
      setAnswer(true);
    } catch (error) {
      showFailure(t('Não foi possível adicionar', 'Could not add it'), error);
    } finally {
      setAdding(false);
    }
  }, []);

  useFocusEffect(
    useCallback(() => {
      const look = () => void (get().computers.length > 0 ? reload() : lookForAll());
      let wasAway = false;
      const returns = AppState.addEventListener('change', (state) => {
        if (state === 'active' && wasAway) look();
        wasAway = state === 'background' || (wasAway && state !== 'active');
      });
      look();
      return () => {
        returns.remove();
        Eagle.stopSearch();
      };
    }, [reload, lookForAll]),
  );

  return { computers, search, progress, isAdding, hasAnswer, reload, lookForAll, add };
}
