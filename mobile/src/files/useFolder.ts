import * as DocumentPicker from 'expo-document-picker';
import { File } from 'expo-file-system';
import * as Sharing from 'expo-sharing';
import { useEffect, useState } from 'react';

import Eagle, { type Entry } from '../../modules/eagle';
import { showFailure } from '../lib/dialogs';
import { t } from '../lib/i18n';

export function join(folder: string, name: string): string {
  return `${folder.replace(/\/$/, '')}/${name}`;
}

type Listing = { entries: Entry[] | null; problem: string | null };

async function read(address: string, path: string): Promise<Partial<Listing>> {
  try {
    return { entries: await Eagle.list(address, path), problem: null };
  } catch (error) {
    return { problem: (error as Error).message };
  }
}

export function useFolder(address: string, path: string) {
  const [listing, setListing] = useState<Listing>({ entries: null, problem: null });
  const [transferring, setTransferring] = useState<string | null>(null);

  useEffect(() => {
    let isCurrent = true;
    void read(address, path).then((found) => {
      if (isCurrent) setListing((shown) => ({ ...shown, ...found }));
    });
    return () => {
      isCurrent = false;
    };
  }, [address, path]);

  const load = async () => {
    const found = await read(address, path);
    setListing((shown) => ({ ...shown, ...found }));
  };

  const attempt = async (work: () => Promise<void>) => {
    try {
      await work();
    } catch (error) {
      showFailure(t('Não deu certo', 'That did not work'), error);
    } finally {
      setTransferring(null);
    }
  };

  const change = (work: () => Promise<void>) =>
    attempt(async () => {
      await work();
      await load();
    });

  const share = (name: string) =>
    attempt(async () => {
      setTransferring(name);
      await Sharing.shareAsync(await Eagle.download(address, join(path, name)));
    });

  const upload = async () => {
    const picked = await DocumentPicker.getDocumentAsync({ multiple: true, copyToCacheDirectory: true });
    if (picked.canceled) return;
    await attempt(async () => {
      try {
        for (const { name, uri } of picked.assets) {
          setTransferring(name);
          await Eagle.upload(address, uri, join(path, name));
        }
      } finally {
        picked.assets.forEach(({ uri }) => new File(uri).delete());
      }
    });
    await load();
  };

  return {
    ...listing,
    transferring,
    load,
    share,
    upload,
    makeFolder: (name: string) => change(() => Eagle.makeDir(address, join(path, name))),
    rename: (from: string, to: string) => change(() => Eagle.move(address, join(path, from), join(path, to))),
    remove: (name: string) => change(() => Eagle.remove(address, join(path, name))),
  };
}
