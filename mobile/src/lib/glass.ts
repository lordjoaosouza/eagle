import { background, buttonStyle, glassEffect, shapes } from '@expo/ui/swift-ui/modifiers';
import { Platform } from 'react-native';

const FIRST_WITH_GLASS = 26;

export const hasGlass = Platform.OS === 'ios' && parseInt(Platform.Version, 10) >= FIRST_WITH_GLASS;

export const glassButton = buttonStyle(hasGlass ? 'glass' : 'bordered');

export const mainButton = buttonStyle(hasGlass ? 'glassProminent' : 'borderedProminent');

export const glassCapsule = hasGlass
  ? glassEffect({ glass: { variant: 'regular', interactive: true }, shape: 'capsule' })
  : background({ type: 'material', material: 'thin' }, shapes.capsule());
