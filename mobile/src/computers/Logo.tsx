import { Image, PlatformColor, StyleSheet, View } from 'react-native';

import type { Computer } from '../../modules/eagle';
import { logoOf } from '../lib/os';

export function Logo({ computer: { os, online } }: { computer: Computer }) {
  return (
    <View style={[styles.tile, !online && styles.off]}>
      <Image source={logoOf(os)} style={styles.logo} tintColor="white" />
    </View>
  );
}

const styles = StyleSheet.create({
  tile: {
    width: 40,
    height: 40,
    borderRadius: 10,
    borderCurve: 'continuous',
    backgroundColor: PlatformColor('systemBlue'),
    alignItems: 'center',
    justifyContent: 'center',
  },
  off: { backgroundColor: PlatformColor('systemGray3') },
  logo: { width: 24, height: 24 },
});
