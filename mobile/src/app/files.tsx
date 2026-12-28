import { HStack, Host, List, ProgressView, Text } from '@expo/ui/swift-ui';
import {
  foregroundStyle,
  frame,
  lineLimit,
  listRowSeparator,
  listStyle,
  multilineTextAlignment,
  padding,
  refreshable,
} from '@expo/ui/swift-ui/modifiers';
import { router, Stack, useLocalSearchParams } from 'expo-router';
import { Alert, StyleSheet } from 'react-native';

import type { Entry } from '../../modules/eagle';
import { EntryRow } from '../files/EntryRow';
import { join, useFolder } from '../files/useFolder';
import { askForName } from '../lib/dialogs';
import { t } from '../lib/i18n';

const secondary = foregroundStyle({ type: 'hierarchical', style: 'secondary' });

export default function FilesPage() {
  const { address, name, path = '/' } = useLocalSearchParams<{ address: string; name: string; path: string }>();
  const folder = useFolder(address, path);
  const isLoading = folder.entries === null && !folder.problem;

  const makeFolder = () => askForName(t('Nova pasta', 'New folder'), '', folder.makeFolder);

  const confirmRemoval = (entry: Entry) =>
    Alert.alert(
      t(`Apagar “${entry.name}”?`, `Delete “${entry.name}”?`),
      entry.dir
        ? t(
            'A pasta e tudo dentro dela serão apagados no outro computador.',
            'The folder and everything in it will be deleted on the other computer.',
          )
        : t('O arquivo será apagado no outro computador.', 'The file will be deleted on the other computer.'),
      [
        { text: t('Cancelar', 'Cancel'), style: 'cancel' },
        { text: t('Apagar', 'Delete'), style: 'destructive', onPress: () => void folder.remove(entry.name) },
      ],
    );

  const rename = (entry: Entry) =>
    askForName(t('Renomear', 'Rename'), entry.name, (to) => void folder.rename(entry.name, to));

  const open = (entry: Entry) => {
    if (entry.dir) router.push({ pathname: '/files', params: { address, name, path: join(path, entry.name) } });
    else void folder.share(entry.name);
  };

  return (
    <>
      <Stack.Screen
        options={{
          title: path === '/' ? name : path.split('/').pop(),
          unstable_headerRightItems: () => [
            {
              type: 'menu',
              label: t('Adicionar', 'Add'),
              icon: { type: 'sfSymbol', name: 'plus' },
              menu: {
                items: [
                  {
                    type: 'action',
                    label: t('Enviar arquivos', 'Send files'),
                    icon: { type: 'sfSymbol', name: 'square.and.arrow.up' },
                    onPress: () => void folder.upload(),
                  },
                  {
                    type: 'action',
                    label: t('Nova pasta', 'New folder'),
                    icon: { type: 'sfSymbol', name: 'folder.badge.plus' },
                    onPress: makeFolder,
                  },
                ],
              },
            },
          ],
        }}
      />
      <Host style={styles.page}>
        <List modifiers={[listStyle('plain'), refreshable(folder.load)]}>
          {folder.transferring ? (
            <HStack spacing={10}>
              <ProgressView />
              <Text modifiers={[lineLimit(1), secondary]}>{folder.transferring}</Text>
            </HStack>
          ) : null}
          {folder.entries?.length ? null : <Nothing isLoading={isLoading} text={folder.problem} />}
          <List.ForEach data={folder.entries ?? []} keyExtractor={(entry) => entry.name}>
            {({ item }) => (
              <EntryRow
                entry={item}
                onOpen={() => open(item)}
                onShare={() => void folder.share(item.name)}
                onRename={() => rename(item)}
                onRemove={() => confirmRemoval(item)}
              />
            )}
          </List.ForEach>
        </List>
      </Host>
    </>
  );
}

function Nothing({ isLoading, text }: { isLoading: boolean; text: string | null }) {
  const place = [frame({ maxWidth: Infinity }), padding({ top: 40 }), listRowSeparator('hidden')];
  if (isLoading) return <ProgressView modifiers={place} />;
  return (
    <Text modifiers={[multilineTextAlignment('center'), secondary, ...place]}>
      {text ?? t('Pasta vazia', 'Empty folder')}
    </Text>
  );
}

const styles = StyleSheet.create({ page: { flex: 1 } });
