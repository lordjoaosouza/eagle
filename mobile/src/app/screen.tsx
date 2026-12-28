import { Host, Text } from '@expo/ui/swift-ui';
import { font, multilineTextAlignment, padding } from '@expo/ui/swift-ui/modifiers';
import { useEvent } from 'expo';
import { router, useLocalSearchParams } from 'expo-router';
import { useEffect, useState } from 'react';
import { StyleSheet, View } from 'react-native';
import { SafeAreaProvider, useSafeAreaInsets } from 'react-native-safe-area-context';

import Eagle, { Screen, type OsKey, type SessionState } from '../../modules/eagle';
import { glassCapsule } from '../lib/glass';
import { get, useSaved } from '../lib/store';
import { Away } from '../session/Away';
import { KeyBar } from '../session/KeyBar';
import { Toolbar } from '../session/Toolbar';

export default function ScreenPage() {
  return (
    <SafeAreaProvider>
      <Session />
    </SafeAreaProvider>
  );
}

function Session() {
  const { address, name, os } = useLocalSearchParams<{ address: string; name: string; os: OsKey }>();
  const { mode } = useSaved();
  const connecting: SessionState = { phase: 'connecting', name, os };
  const state = useEvent(Eagle, 'onState', connecting);
  const [isKeyboardOpen, setKeyboardOpen] = useState(false);
  const insets = useSafeAreaInsets();
  const isLive = state.phase === 'connected';

  useEffect(() => {
    const { quality, audio } = get();
    Eagle.connect(address, name, os, quality, audio);
    return () => Eagle.disconnect();
  }, [address, name, os]);

  const close = () => {
    Eagle.disconnect();
    router.back();
  };

  return (
    <View style={styles.page}>
      <Screen
        style={StyleSheet.absoluteFill}
        mode={mode}
        keyboard={isKeyboardOpen && isLive}
        onKeyboard={(e) => setKeyboardOpen(e.nativeEvent.visible)}
      />
      {isLive ? null : <Away state={state} name={name} os={os} onRetry={() => Eagle.retry()} onClose={close} />}
      {isLive && state.notice ? (
        <View style={[styles.notice, { top: insets.top + 64 }]}>
          <Host matchContents colorScheme="dark">
            <Text
              modifiers={[
                font({ textStyle: 'subheadline' }),
                multilineTextAlignment('center'),
                padding({ horizontal: 18, vertical: 10 }),
                glassCapsule,
              ]}
            >
              {state.notice}
            </Text>
          </Host>
        </View>
      ) : null}
      {isLive && isKeyboardOpen ? <KeyBar /> : null}
      {state.phase === 'ended' ? null : (
        <Toolbar
          os={os}
          state={state}
          isKeyboardOpen={isKeyboardOpen}
          onToggleKeyboard={() => setKeyboardOpen(!isKeyboardOpen)}
          onClose={close}
        />
      )}
    </View>
  );
}

const styles = StyleSheet.create({
  page: { flex: 1, backgroundColor: 'black' },
  notice: { position: 'absolute', alignSelf: 'center', maxWidth: 520, marginHorizontal: 24 },
});
