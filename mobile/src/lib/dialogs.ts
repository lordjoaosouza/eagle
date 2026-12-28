import { Alert } from 'react-native';

import { t } from './i18n';

export function askForName(title: string, current: string, onName: (name: string) => void) {
  const accept = (text: string) => {
    const name = text.trim();
    if (name && name !== current) onName(name);
  };
  Alert.prompt(title, undefined, accept, 'plain-text', current);
}

export function askForComputerName(current: string, onName: (name: string) => void) {
  Alert.prompt(
    t('Renomear', 'Rename'),
    t('Deixe vazio para usar o nome na tailnet.', 'Leave it empty to use the name on the tailnet.'),
    (text) => onName(text.trim()),
    'plain-text',
    current,
  );
}

export function askForAddress(onAddress: (host: string) => void) {
  Alert.prompt(
    t('Adicionar computador', 'Add a computer'),
    t(
      'O nome dele na sua tailnet, como macbook, ou o endereço 100.x de um computador com o Eagle.',
      'Its name on your tailnet, like macbook, or the 100.x address of a computer running Eagle.',
    ),
    onAddress,
    'plain-text',
    '',
    'url',
  );
}

export function showFailure(title: string, error: unknown) {
  Alert.alert(title, error instanceof Error ? error.message : String(error));
}
