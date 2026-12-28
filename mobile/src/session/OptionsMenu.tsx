import { Menu, Picker, Section, Text, Toggle } from '@expo/ui/swift-ui';
import { accessibilityLabel, disabled, pickerStyle, tag } from '@expo/ui/swift-ui/modifiers';

import Eagle, { type PointerMode, type Quality, type SessionState } from '../../modules/eagle';
import { t } from '../lib/i18n';
import { update } from '../lib/store';
import { ToolIcon } from './Tool';

type Props = { state: SessionState; mode: PointerMode; isOff: boolean };

const qualities: [Quality, string][] = [
  ['auto', t('Automática', 'Automatic')],
  ['max', t('Máxima', 'Highest')],
  ['saver', t('Economia de dados', 'Data saver')],
];

const modes: [PointerMode, string][] = [
  ['trackpad', t('Usar como trackpad', 'Use as a trackpad')],
  ['touch', t('Tocar onde clicar', 'Tap where to click')],
];

export function OptionsMenu({ state, mode, isOff }: Props) {
  const { displays = [], display, quality, audio, width, height, codec, fps, rtt } = state;

  const chooseQuality = (chosen: Quality) => {
    Eagle.setQuality(chosen);
    update({ quality: chosen });
  };
  const chooseAudio = (isOn: boolean) => {
    Eagle.setAudio(isOn);
    update({ audio: isOn });
  };

  return (
    <Menu
      label={<ToolIcon name="ellipsis" isOff={isOff} />}
      modifiers={[accessibilityLabel(t('Opções', 'Options')), disabled(isOff)]}
    >
      <Section title={`${width}×${height} · ${codec ?? ''}\n${fps} fps · ${rtt} ms`}>
        <Toggle label={t('Som', 'Sound')} systemImage="speaker.wave.2" isOn={audio} onIsOnChange={chooseAudio} />
      </Section>
      <Picker
        label={t('Toque', 'Touch')}
        selection={mode}
        onSelectionChange={(chosen) => update({ mode: chosen })}
        modifiers={[pickerStyle('inline')]}
      >
        {choices(modes)}
      </Picker>
      <Section>
        <Picker
          label={t('Qualidade', 'Quality')}
          systemImage="slider.horizontal.3"
          selection={quality}
          onSelectionChange={chooseQuality}
          modifiers={[pickerStyle('menu')]}
        >
          {choices(qualities)}
        </Picker>
        {displays.length > 1 ? (
          <Picker
            label={t('Tela', 'Display')}
            systemImage="display"
            selection={display}
            onSelectionChange={(id) => Eagle.setDisplay(id)}
            modifiers={[pickerStyle('menu')]}
          >
            {choices(displays.map((d, i) => [d.id, d.name || `${t('Tela', 'Display')} ${i + 1}`]))}
          </Picker>
        ) : null}
      </Section>
    </Menu>
  );
}

function choices(options: [string, string][]) {
  return options.map(([value, name]) => (
    <Text key={value} modifiers={[tag(value)]}>
      {name}
    </Text>
  ));
}
