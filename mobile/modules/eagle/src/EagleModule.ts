import { NativeModule, requireNativeModule } from 'expo';

import type { Computer, EagleEvents, Entry, KeyName, Quality } from './types';

declare class EagleModule extends NativeModule<EagleEvents> {
  computers(host: string): Promise<Computer[]>;
  search(): Promise<Computer[] | null>;
  stopSearch(): void;
  inTailnet(computers: Computer[]): Promise<string[]>;
  shareWithWatch(computers: Computer[]): void;

  connect(host: string, name: string, os: string, quality: Quality, audio: boolean): void;
  disconnect(): void;
  retry(): void;
  setDisplay(id: string): void;
  setQuality(quality: Quality): void;
  setAudio(on: boolean): void;
  press(key: KeyName, modifiers: KeyName[]): void;
  sendClipboard(): Promise<boolean>;

  list(host: string, path: string): Promise<Entry[]>;
  download(host: string, path: string): Promise<string>;
  upload(host: string, uri: string, path: string): Promise<void>;
  makeDir(host: string, path: string): Promise<void>;
  move(host: string, from: string, to: string): Promise<void>;
  remove(host: string, path: string): Promise<void>;
}

export default requireNativeModule<EagleModule>('Eagle');
