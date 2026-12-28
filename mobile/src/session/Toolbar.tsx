import { Button, HStack, Host, Image } from '@expo/ui/swift-ui';
import {
  accessibilityLabel,
  buttonStyle,
  contentShape,
  disabled,
  frame,
  padding,
  shapes,
} from '@expo/ui/swift-ui/modifiers';
import * as Haptics from 'expo-haptics';
import type { SFSymbol } from 'sf-symbols-typescript';
import { useState } from 'react';
import { StyleSheet, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

import Eagle, { type OsKey, type SessionState } from '../../modules/eagle';
import { glassCapsule } from '../lib/glass';
import { t } from '../lib/i18n';
import { useSaved } from '../lib/store';
import { OptionsMenu } from './OptionsMenu';
import { ShortcutsMenu } from './ShortcutsMenu';
import { ToolIcon } from './Tool';

type Props = {
  os: OsKey;
  state: SessionState;
  isKeyboardOpen: boolean;
  onToggleKeyboard: () => void;
  onClose: () => void;
};

async function sendClipboard() {
  const { Success, Warning } = Haptics.NotificationFeedbackType;
  await Haptics.notificationAsync((await Eagle.sendClipboard()) ? Success : Warning);
}

export function Toolbar({ os, state, isKeyboardOpen, onToggleKeyboard, onClose }: Props) {
  const { mode } = useSaved();
  const insets = useSafeAreaInsets();
  const [isOpen, setOpen] = useState(true);
  const isOff = state.phase !== 'connected';

  return (
    <View style={[styles.place, { top: Math.max(insets.top, 8) }]} pointerEvents="box-none">
      <Host key={String(isOpen)} matchContents colorScheme="dark" ignoreSafeArea="all">
        {isOpen ? (
          <HStack spacing={2} modifiers={[padding({ all: 5 }), glassCapsule]}>
            <Tool icon="xmark" label={t('Desconectar', 'Disconnect')} onPress={onClose} />
            <Tool
              icon="keyboard"
              label={t('Teclado', 'Keyboard')}
              isOn={isKeyboardOpen}
              isOff={isOff}
              onPress={onToggleKeyboard}
            />
            <ShortcutsMenu isMac={(state.os ?? os) === 'mac'} isOff={isOff} />
            <Tool
              icon="doc.on.clipboard"
              label={t('Enviar o que copiei', 'Send what I copied')}
              isOff={isOff}
              onPress={() => void sendClipboard()}
            />
            <OptionsMenu state={state} mode={mode} isOff={isOff} />
            <Tool icon="chevron.up" label={t('Esconder a barra', 'Hide the bar')} onPress={() => setOpen(false)} />
          </HStack>
        ) : (
          <Button
            onPress={() => setOpen(true)}
            modifiers={[buttonStyle('plain'), accessibilityLabel(t('Mostrar a barra', 'Show the bar'))]}
          >
            <Image
              systemName="chevron.down"
              size={13}
              color="white"
              modifiers={[frame({ width: 56, height: 28 }), contentShape(shapes.capsule()), glassCapsule]}
            />
          </Button>
        )}
      </Host>
    </View>
  );
}

type ToolProps = { icon: SFSymbol; label: string; onPress: () => void; isOn?: boolean; isOff?: boolean };

function Tool({ icon, label, onPress, isOn, isOff }: ToolProps) {
  const press = () => {
    void Haptics.selectionAsync();
    onPress();
  };
  return (
    <Button onPress={press} modifiers={[buttonStyle('plain'), accessibilityLabel(label), disabled(isOff ?? false)]}>
      <ToolIcon name={icon} isOn={isOn} />
    </Button>
  );
}

const styles = StyleSheet.create({
  place: { position: 'absolute', left: 0, right: 0, alignItems: 'center' },
});
