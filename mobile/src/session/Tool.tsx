import { Image } from '@expo/ui/swift-ui';
import { background, contentShape, frame, shapes } from '@expo/ui/swift-ui/modifiers';
import type { SFSymbol } from 'sf-symbols-typescript';

const LIT = 'rgba(255,255,255,0.22)';
const OFF = 'rgba(255,255,255,0.45)';

type Props = { name: SFSymbol; isOn?: boolean; isOff?: boolean };

export function ToolIcon({ name, isOn = false, isOff = false }: Props) {
  return (
    <Image
      systemName={name}
      size={19}
      color={isOff ? OFF : 'white'}
      modifiers={[
        frame({ width: 44, height: 40 }),
        background(isOn ? LIT : 'clear', shapes.capsule()),
        contentShape(shapes.capsule()),
      ]}
    />
  );
}
