import { requireNativeView } from 'expo';
import type { ComponentType } from 'react';

import type { ScreenProps } from './types';

const Screen: ComponentType<ScreenProps> = requireNativeView('Eagle');

export default Screen;
