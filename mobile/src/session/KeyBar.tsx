import { Button, GlassEffectContainer, HStack, Host, ScrollView } from '@expo/ui/swift-ui';
import { padding, scrollIndicators } from '@expo/ui/swift-ui/modifiers';
import { useEffect, useState } from 'react';
import { Keyboard, StyleSheet } from 'react-native';

import Eagle, { type KeyName } from '../../modules/eagle';
import { glassButton } from '../lib/glass';

const GAP = 8;

const keys: [string, KeyName][] = [
  ['esc', 'escape'],
  ['tab', 'tab'],
  ['←', 'left'],
  ['↑', 'up'],
  ['↓', 'down'],
  ['→', 'right'],
  ['home', 'home'],
  ['end', 'end'],
  ['pg↑', 'pageUp'],
  ['pg↓', 'pageDown'],
  ['del', 'delete'],
];

function useKeyboardHeight(): number {
  const [height, setHeight] = useState(Keyboard.metrics()?.height ?? 0);
  useEffect(() => {
    const listeners = [
      Keyboard.addListener('keyboardWillChangeFrame', (e) => setHeight(e.endCoordinates.height)),
      Keyboard.addListener('keyboardWillHide', () => setHeight(0)),
    ];
    return () => listeners.forEach((listener) => listener.remove());
  }, []);
  return height;
}

export function KeyBar() {
  const bottom = useKeyboardHeight() + GAP;
  return (
    <Host style={[styles.place, { bottom }]} colorScheme="dark" ignoreSafeArea="all">
      <ScrollView axes="horizontal" modifiers={[scrollIndicators('hidden')]}>
        <GlassEffectContainer spacing={GAP}>
          <HStack spacing={GAP} modifiers={[padding({ horizontal: GAP })]}>
            {keys.map(([text, key]) => (
              <Button key={key} label={text} onPress={() => Eagle.press(key, [])} modifiers={[glassButton]} />
            ))}
          </HStack>
        </GlassEffectContainer>
      </ScrollView>
    </Host>
  );
}

const styles = StyleSheet.create({
  place: { position: 'absolute', left: 0, right: 0, height: 44 },
});
