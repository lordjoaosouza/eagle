import { Host, List, ProgressView, Section, Text } from '@expo/ui/swift-ui';
import { listStyle, refreshable } from '@expo/ui/swift-ui/modifiers';
import { Stack } from 'expo-router';
import { StyleSheet } from 'react-native';

import { ComputerRow } from '../computers/ComputerRow';
import { useComputers } from '../computers/useComputers';
import { Welcome } from '../computers/Welcome';
import { askForAddress } from '../lib/dialogs';
import { t } from '../lib/i18n';

export default function ComputersPage() {
  const { computers, search, progress, isAdding, hasAnswer, reload, lookForAll, add } = useComputers();

  const footer = hasAnswer
    ? t('Toque para ver a tela. Toque e segure para renomear.', 'Tap to see the screen. Touch and hold to rename.')
    : t(
        'Nenhum computador respondeu. Confira se o Tailscale está conectado neste iPhone.',
        'No computer answered. Check that Tailscale is connected on this iPhone.',
      );

  return (
    <>
      <Stack.Screen
        options={{
          unstable_headerRightItems: () => [
            {
              type: 'menu',
              label: t('Adicionar', 'Add'),
              icon: { type: 'sfSymbol', name: 'plus' },
              menu: {
                items: [
                  {
                    type: 'action',
                    label: t('Procurar na tailnet', 'Look on the tailnet'),
                    icon: { type: 'sfSymbol', name: 'magnifyingglass' },
                    onPress: () => void lookForAll(),
                  },
                  {
                    type: 'action',
                    label: t('Digitar o endereço', 'Type the address'),
                    icon: { type: 'sfSymbol', name: 'keyboard' },
                    onPress: () => askForAddress((host) => void add(host)),
                  },
                ],
              },
            },
          ],
        }}
      />
      <Host style={styles.page}>
        {computers.length === 0 && search !== 'done' ? (
          <Welcome
            search={search}
            progress={progress}
            isAdding={isAdding}
            onSearch={() => void lookForAll()}
            onAdd={(host) => void add(host)}
          />
        ) : (
          <List modifiers={[listStyle('insetGrouped'), refreshable(reload)]}>
            <Section footer={<Text>{footer}</Text>}>
              {computers.map((computer) => (
                <ComputerRow key={computer.id} computer={computer} />
              ))}
            </Section>
            {search === 'running' ? (
              <Section>
                <ProgressView value={progress}>
                  <Text>{t('Procurando na tailnet…', 'Looking on the tailnet…')}</Text>
                </ProgressView>
              </Section>
            ) : null}
          </List>
        )}
      </Host>
    </>
  );
}

const styles = StyleSheet.create({ page: { flex: 1 } });
