import { Button, ContextMenu, HStack, RNHostView, Spacer, Text } from '@expo/ui/swift-ui';
import {
  accessibilityLabel,
  buttonStyle,
  contentShape,
  disabled,
  foregroundStyle,
  imageScale,
  labelStyle,
  lineLimit,
  shapes,
} from '@expo/ui/swift-ui/modifiers';
import { router } from 'expo-router';
import { Alert } from 'react-native';

import type { Computer } from '../../modules/eagle';
import { askForComputerName } from '../lib/dialogs';
import { t } from '../lib/i18n';
import { rename } from '../lib/store';
import { Logo } from './Logo';

const SPACE = 14;

export function ComputerRow({ computer }: { computer: Computer }) {
  const { id, address, name, online, os } = computer;

  const openScreen = () => {
    if (online) router.push({ pathname: '/screen', params: { address, name, os } });
    else Alert.alert(name, t('Ele está desligado ou fora do Tailscale.', 'It is off or not on Tailscale.'));
  };
  const openFiles = () => router.push({ pathname: '/files', params: { address, name, path: '/' } });
  const askForName = () => askForComputerName(name, (chosen) => rename(id, chosen));

  return (
    <ContextMenu>
      <ContextMenu.Trigger>
        <HStack spacing={SPACE}>
          <Button
            onPress={openScreen}
            modifiers={[buttonStyle('plain'), accessibilityLabel(online ? name : `${name}, ${t('desligado', 'off')}`)]}
          >
            <HStack spacing={SPACE} modifiers={[contentShape(shapes.rectangle())]}>
              <RNHostView matchContents>
                <Logo computer={computer} />
              </RNHostView>
              <Text
                modifiers={[
                  lineLimit(1),
                  foregroundStyle({ type: 'hierarchical', style: online ? 'primary' : 'secondary' }),
                ]}
              >
                {name}
              </Text>
              <Spacer />
            </HStack>
          </Button>
          <Button
            systemImage="folder"
            label={t('Arquivos', 'Files')}
            onPress={openFiles}
            modifiers={[buttonStyle('borderless'), labelStyle('iconOnly'), imageScale('large'), disabled(!online)]}
          />
        </HStack>
      </ContextMenu.Trigger>
      <ContextMenu.Items>
        <Button
          systemImage="display"
          label={t('Ver a tela', 'See the screen')}
          onPress={openScreen}
          modifiers={[disabled(!online)]}
        />
        <Button
          systemImage="folder"
          label={t('Arquivos', 'Files')}
          onPress={openFiles}
          modifiers={[disabled(!online)]}
        />
        <Button systemImage="pencil" label={t('Renomear', 'Rename')} onPress={askForName} />
      </ContextMenu.Items>
    </ContextMenu>
  );
}
