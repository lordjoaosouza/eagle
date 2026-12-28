import { Button, List, ProgressView, RNHostView, Section, Text, TextField, VStack } from '@expo/ui/swift-ui';
import {
  autocorrectionDisabled,
  controlSize,
  disabled,
  font,
  foregroundStyle,
  frame,
  keyboardType,
  listRowBackground,
  listRowInsets,
  listStyle,
  multilineTextAlignment,
  onSubmit,
  padding,
  submitLabel,
  textInputAutocapitalization,
} from '@expo/ui/swift-ui/modifiers';
import { useState } from 'react';
import { Image, StyleSheet } from 'react-native';

import { glassButton, mainButton } from '../lib/glass';
import { t } from '../lib/i18n';
import type { Search } from './useComputers';

type Props = {
  search: Exclude<Search, 'done'>;
  progress: number;
  isAdding: boolean;
  onSearch: () => void;
  onAdd: (host: string) => void;
};

const clearRow = [listRowBackground('clear'), listRowInsets({ top: 0, leading: 0, bottom: 0, trailing: 0 })];
const fullWidth = frame({ maxWidth: Infinity });

function explain(search: Props['search']): [title: string, text: string] {
  switch (search) {
    case 'running':
      return [
        t('Procurando computadores', 'Looking for computers'),
        t('O Eagle está procurando na sua tailnet.', 'Eagle is looking on your tailnet.'),
      ];
    case 'tailscaleIsOff':
      return [
        t('O Tailscale está desligado', 'Tailscale is off'),
        t(
          'Abra o Tailscale neste iPhone, conecte e volte aqui.',
          'Open Tailscale on this iPhone, connect and come back.',
        ),
      ];
    case 'foundNothing':
      return [
        t('Nenhum computador encontrado', 'No computers found'),
        t(
          'Confira se o Eagle está aberto no computador, ou digite o nome dele na sua tailnet.',
          'Check that Eagle is open on the computer, or type its name on your tailnet.',
        ),
      ];
  }
}

export function Welcome({ search, progress, isAdding, onSearch, onAdd }: Props) {
  const [title, text] = explain(search);
  return (
    <List modifiers={[listStyle('insetGrouped')]}>
      <Section modifiers={clearRow}>
        <VStack spacing={8} modifiers={[fullWidth, padding({ top: 32, bottom: 8 })]}>
          <RNHostView matchContents>
            <Image source={require('../../assets/eagle.png')} style={styles.mark} />
          </RNHostView>
          <Text modifiers={[font({ textStyle: 'title2', weight: 'semibold' }), multilineTextAlignment('center')]}>
            {title}
          </Text>
          <Text
            modifiers={[
              foregroundStyle({ type: 'hierarchical', style: 'secondary' }),
              multilineTextAlignment('center'),
              padding({ horizontal: 16 }),
            ]}
          >
            {text}
          </Text>
          {search === 'running' ? (
            <ProgressView value={progress} modifiers={[frame({ maxWidth: 200 }), padding({ top: 16 })]} />
          ) : null}
        </VStack>
      </Section>
      {search === 'foundNothing' ? <AddressField isAdding={isAdding} onAdd={onAdd} /> : null}
      {search === 'running' ? null : (
        <Section modifiers={clearRow}>
          <Button onPress={onSearch} modifiers={[glassButton, controlSize('large')]}>
            <Text modifiers={[fullWidth]}>{t('Procurar de novo', 'Look again')}</Text>
          </Button>
        </Section>
      )}
    </List>
  );
}

function AddressField({ isAdding, onAdd }: Pick<Props, 'isAdding' | 'onAdd'>) {
  const [host, setHost] = useState('');
  const add = () => onAdd(host);
  return (
    <>
      <Section>
        <TextField
          placeholder={t('macbook ou 100.x.y.z', 'macbook or 100.x.y.z')}
          onTextChange={setHost}
          modifiers={[
            autocorrectionDisabled(),
            textInputAutocapitalization('never'),
            keyboardType('url'),
            submitLabel('go'),
            onSubmit(add),
          ]}
        />
      </Section>
      <Section modifiers={clearRow}>
        <Button onPress={add} modifiers={[mainButton, controlSize('large'), disabled(isAdding || !host.trim())]}>
          <Text modifiers={[fullWidth]}>{isAdding ? t('Adicionando…', 'Adding…') : t('Adicionar', 'Add')}</Text>
        </Button>
      </Section>
    </>
  );
}

const styles = StyleSheet.create({ mark: { width: 72, height: 72 } });
