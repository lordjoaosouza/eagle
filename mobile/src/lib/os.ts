import type { ImageSourcePropType } from 'react-native';

import type { OsKey } from '../../modules/eagle';

const apple = require('../../assets/os/apple.png');

const logos: Record<OsKey, ImageSourcePropType> = {
  mac: apple,
  ios: apple,
  windows: require('../../assets/os/windows.png'),
  android: require('../../assets/os/android.png'),
  linux: require('../../assets/os/linux.png'),
  ubuntu: require('../../assets/os/ubuntu.png'),
  homeassistant: require('../../assets/os/homeassistant.png'),
  arch: require('../../assets/os/arch.png'),
  debian: require('../../assets/os/debian.png'),
  fedora: require('../../assets/os/fedora.png'),
  mint: require('../../assets/os/mint.png'),
  manjaro: require('../../assets/os/manjaro.png'),
  opensuse: require('../../assets/os/opensuse.png'),
  popos: require('../../assets/os/popos.png'),
  nixos: require('../../assets/os/nixos.png'),
};

export function logoOf(os: OsKey): ImageSourcePropType {
  return logos[os] ?? logos.linux;
}
