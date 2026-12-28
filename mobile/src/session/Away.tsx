import { Button, HStack, Host } from '@expo/ui/swift-ui';
import { controlSize } from '@expo/ui/swift-ui/modifiers';
import { useEffect, useState } from 'react';
import { ActivityIndicator, Animated, Image, StyleSheet, Text, View } from 'react-native';

import type { OsKey, SessionState } from '../../modules/eagle';
import { glassButton, mainButton } from '../lib/glass';
import { t } from '../lib/i18n';
import { logoOf } from '../lib/os';

type Props = { state: SessionState; name: string; os: OsKey; onRetry: () => void; onClose: () => void };

function explain({ phase, end, why = '' }: SessionState): [status: string, detail: string] {
  if (phase === 'lost') return [t('A conexão caiu', 'The connection dropped'), t('Tentando de novo…', 'Trying again…')];
  if (phase !== 'ended') return [t('Conectando…', 'Connecting…'), ''];
  switch (end) {
    case 'byThem':
      return [t('Desconectado do outro lado', 'Disconnected from the other side'), why];
    case 'offline':
      return [t('Fora do ar', 'Offline'), why];
    default:
      return [t('Não foi possível conectar', 'Could not connect'), why];
  }
}

function usePulse(isOn: boolean) {
  const [opacity] = useState(() => new Animated.Value(1));
  useEffect(() => {
    if (!isOn) return;
    const fadeTo = (toValue: number) => Animated.timing(opacity, { toValue, duration: 900, useNativeDriver: true });
    const loop = Animated.loop(Animated.sequence([fadeTo(0.35), fadeTo(1)]));
    loop.start();
    return () => loop.stop();
  }, [isOn, opacity]);
  return isOn ? opacity : 1;
}

export function Away({ state, name, os, onRetry, onClose }: Props) {
  const hasEnded = state.phase === 'ended';
  const opacity = usePulse(!hasEnded);
  const [status, detail] = explain(state);

  return (
    <View style={styles.page}>
      <Animated.View style={{ opacity }}>
        <Image source={logoOf(state.os ?? os)} style={styles.logo} tintColor="rgba(255,255,255,0.85)" />
      </Animated.View>
      <Text style={styles.name}>{name}</Text>
      <Text style={styles.status}>{status}</Text>
      {detail ? <Text style={styles.detail}>{detail}</Text> : null}
      {state.phase === 'connecting' ? <ActivityIndicator color="white" style={styles.progress} /> : null}
      {hasEnded ? (
        <Host matchContents colorScheme="dark" style={styles.buttons}>
          <HStack spacing={12} modifiers={[controlSize('large')]}>
            <Button label={t('Tentar de novo', 'Try again')} onPress={onRetry} modifiers={[mainButton]} />
            <Button label={t('Fechar', 'Close')} onPress={onClose} modifiers={[glassButton]} />
          </HStack>
        </Host>
      ) : null}
    </View>
  );
}

const styles = StyleSheet.create({
  page: {
    position: 'absolute',
    top: 0,
    left: 0,
    right: 0,
    bottom: 0,
    backgroundColor: '#2c2c2e',
    alignItems: 'center',
    justifyContent: 'center',
    padding: 32,
  },
  logo: { width: 72, height: 72, marginBottom: 18 },
  name: { color: 'white', fontSize: 24, fontWeight: '600' },
  status: { color: 'rgba(255,255,255,0.85)', fontSize: 17, marginTop: 8 },
  detail: { color: 'rgba(255,255,255,0.6)', fontSize: 15, marginTop: 6, textAlign: 'center', maxWidth: 420 },
  progress: { marginTop: 20 },
  buttons: { marginTop: 28 },
});
