import type { StyleProp, ViewStyle } from 'react-native';

export type OsKey =
  | 'mac'
  | 'windows'
  | 'ios'
  | 'android'
  | 'linux'
  | 'ubuntu'
  | 'homeassistant'
  | 'arch'
  | 'debian'
  | 'fedora'
  | 'mint'
  | 'manjaro'
  | 'opensuse'
  | 'popos'
  | 'nixos';

export type Computer = {
  id: string;
  name: string;
  os: OsKey;
  address: string;
  online: boolean;
};

export type Quality = 'auto' | 'max' | 'saver';

export type PointerMode = 'trackpad' | 'touch';

export type KeyName =
  | 'escape'
  | 'tab'
  | 'space'
  | 'delete'
  | 'f4'
  | 'left'
  | 'up'
  | 'down'
  | 'right'
  | 'home'
  | 'end'
  | 'pageUp'
  | 'pageDown'
  | 'a'
  | 'c'
  | 't'
  | 'v'
  | 'w'
  | 'x'
  | 'z'
  | 'leftCtrl'
  | 'leftAlt'
  | 'leftMeta';

export type Display = { id: string; name: string };

export type SessionState = {
  phase: 'idle' | 'connecting' | 'connected' | 'lost' | 'ended';
  end?: 'byThem' | 'offline' | 'refused';
  why?: string;
  name?: string;
  os?: OsKey;
  displays?: Display[];
  display?: string;
  notice?: string;
  fps?: number;
  rtt?: number;
  width?: number;
  height?: number;
  codec?: string | null;
  quality?: Quality;
  audio?: boolean;
};

export type Entry = { name: string; dir: boolean; size: number; modified: number };

export type EagleEvents = {
  onState: (state: SessionState) => void;
  onSearch: (state: { progress: number }) => void;
};

export type ScreenProps = {
  mode: PointerMode;
  keyboard: boolean;
  onKeyboard?: (e: { nativeEvent: { visible: boolean } }) => void;
  style?: StyleProp<ViewStyle>;
};
