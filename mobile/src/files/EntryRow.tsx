import { Button, ContextMenu, HStack, Image, Spacer, SwipeActions, Text, VStack } from '@expo/ui/swift-ui';
import {
  buttonStyle,
  contentShape,
  font,
  foregroundStyle,
  frame,
  lineLimit,
  shapes,
  tint,
} from '@expo/ui/swift-ui/modifiers';

import { PlatformColor } from 'react-native';

import type { Entry } from '../../modules/eagle';
import { date, size, t } from '../lib/i18n';
import { icon } from './icon';

type Props = {
  entry: Entry;
  onOpen: () => void;
  onShare: () => void;
  onRename: () => void;
  onRemove: () => void;
};

export function EntryRow({ entry, onOpen, onShare, onRename, onRemove }: Props) {
  const modified = date(entry.modified);
  const rename = <Button label={t('Renomear', 'Rename')} systemImage="pencil" onPress={onRename} />;
  const remove = <Button label={t('Apagar', 'Delete')} systemImage="trash" role="destructive" onPress={onRemove} />;

  return (
    <SwipeActions>
      <ContextMenu>
        <ContextMenu.Trigger>
          <Button onPress={onOpen} modifiers={[buttonStyle('plain')]}>
            <HStack spacing={14} modifiers={[contentShape(shapes.rectangle())]}>
              <Image
                systemName={icon(entry)}
                size={24}
                color={PlatformColor(entry.dir ? 'systemBlue' : 'systemGray')}
                modifiers={[frame({ width: 30 })]}
              />
              <VStack alignment="leading" spacing={2}>
                <Text modifiers={[lineLimit(1)]}>{entry.name}</Text>
                <Text
                  modifiers={[
                    font({ textStyle: 'footnote' }),
                    foregroundStyle({ type: 'hierarchical', style: 'secondary' }),
                  ]}
                >
                  {entry.dir ? modified : `${size(entry.size)} · ${modified}`}
                </Text>
              </VStack>
              <Spacer />
            </HStack>
          </Button>
        </ContextMenu.Trigger>
        <ContextMenu.Items>
          {entry.dir ? null : (
            <Button
              label={t('Compartilhar ou salvar', 'Share or save')}
              systemImage="square.and.arrow.up"
              onPress={onShare}
            />
          )}
          {rename}
          {remove}
        </ContextMenu.Items>
      </ContextMenu>
      <SwipeActions.Actions allowsFullSwipe={false}>
        {remove}
        <Button
          label={t('Renomear', 'Rename')}
          systemImage="pencil"
          onPress={onRename}
          modifiers={[tint(PlatformColor('systemOrange'))]}
        />
      </SwipeActions.Actions>
    </SwipeActions>
  );
}
