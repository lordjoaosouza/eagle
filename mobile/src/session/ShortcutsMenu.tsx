import { Button, Menu, Section } from '@expo/ui/swift-ui';
import { accessibilityLabel, disabled } from '@expo/ui/swift-ui/modifiers';
import type { SFSymbol } from 'sf-symbols-typescript';

import Eagle, { type KeyName } from '../../modules/eagle';
import { t } from '../lib/i18n';
import { ToolIcon } from './Tool';

type Shortcut = { name: string; icon: SFSymbol; key: KeyName; modifiers: KeyName[] };

function editing(main: KeyName): Shortcut[] {
  return [
    { name: t('Copiar', 'Copy'), icon: 'doc.on.doc', key: 'c', modifiers: [main] },
    { name: t('Colar', 'Paste'), icon: 'doc.on.clipboard', key: 'v', modifiers: [main] },
    { name: t('Recortar', 'Cut'), icon: 'scissors', key: 'x', modifiers: [main] },
    { name: t('Desfazer', 'Undo'), icon: 'arrow.uturn.backward', key: 'z', modifiers: [main] },
    { name: t('Selecionar tudo', 'Select all'), icon: 'selection.pin.in.out', key: 'a', modifiers: [main] },
  ];
}

function windows(isMac: boolean): Shortcut[] {
  const switching = { name: t('Trocar de janela', 'Switch window'), icon: 'macwindow.on.rectangle' as const };
  const closing = { name: t('Fechar janela', 'Close window'), icon: 'xmark.square' as const };
  if (isMac) {
    return [
      { ...switching, key: 'tab', modifiers: ['leftMeta'] },
      { name: 'Spotlight', icon: 'magnifyingglass', key: 'space', modifiers: ['leftMeta'] },
      { ...closing, key: 'w', modifiers: ['leftMeta'] },
    ];
  }
  return [
    { ...switching, key: 'tab', modifiers: ['leftAlt'] },
    { name: t('Atividades', 'Activities'), icon: 'square.grid.2x2', key: 'leftMeta', modifiers: [] },
    { ...closing, key: 'f4', modifiers: ['leftAlt'] },
    {
      name: t('Abrir o terminal', 'Open the terminal'),
      icon: 'apple.terminal',
      key: 't',
      modifiers: ['leftCtrl', 'leftAlt'],
    },
  ];
}

export function ShortcutsMenu({ isMac, isOff }: { isMac: boolean; isOff: boolean }) {
  return (
    <Menu
      label={<ToolIcon name="command" isOff={isOff} />}
      modifiers={[accessibilityLabel(t('Atalhos', 'Shortcuts')), disabled(isOff)]}
    >
      <Shortcuts items={editing(isMac ? 'leftMeta' : 'leftCtrl')} />
      <Shortcuts items={windows(isMac)} />
    </Menu>
  );
}

function Shortcuts({ items }: { items: Shortcut[] }) {
  return (
    <Section>
      {items.map(({ name, icon, key, modifiers }) => (
        <Button key={name} label={name} systemImage={icon} onPress={() => Eagle.press(key, modifiers)} />
      ))}
    </Section>
  );
}
