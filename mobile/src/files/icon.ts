import type { SFSymbol } from 'sf-symbols-typescript';

import type { Entry } from '../../modules/eagle';

const extensions: [SFSymbol, string[]][] = [
  ['photo', ['png', 'jpg', 'jpeg', 'gif', 'heic', 'webp', 'svg']],
  ['film', ['mp4', 'mov', 'mkv', 'webm', 'avi']],
  ['music.note', ['mp3', 'wav', 'flac', 'ogg', 'm4a']],
  ['doc.zipper', ['zip', 'gz', 'tar', 'xz', '7z', 'rar', 'dmg', 'deb']],
  ['doc.richtext', ['pdf']],
  ['doc.text', ['txt', 'md', 'rs', 'ts', 'tsx', 'js', 'json', 'py', 'sh', 'swift', 'toml', 'yaml', 'yml']],
];

export function icon(entry: Entry): SFSymbol {
  if (entry.dir) return 'folder.fill';
  const extension = entry.name.split('.').pop()?.toLowerCase() ?? '';
  return extensions.find(([, known]) => known.includes(extension))?.[0] ?? 'doc';
}
