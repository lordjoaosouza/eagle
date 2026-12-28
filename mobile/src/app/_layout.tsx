import { DarkTheme, DefaultTheme, Stack, ThemeProvider } from 'expo-router';
import { PlatformColor, useColorScheme } from 'react-native';

import { hasGlass } from '../lib/glass';
import { t } from '../lib/i18n';

export default function Layout() {
  const isDark = useColorScheme() === 'dark';
  return (
    <ThemeProvider value={isDark ? DarkTheme : DefaultTheme}>
      <Stack
        screenOptions={{
          headerLargeTitle: true,
          headerTransparent: true,
          headerBlurEffect: hasGlass ? undefined : 'systemChromeMaterial',
          headerLargeStyle: { backgroundColor: 'transparent' },
          headerBackButtonDisplayMode: 'minimal',
          contentStyle: { backgroundColor: PlatformColor('systemGroupedBackground') },
        }}
      >
        <Stack.Screen name="index" options={{ title: t('Computadores', 'Computers') }} />
        <Stack.Screen
          name="files"
          options={{ headerLargeTitle: false, contentStyle: { backgroundColor: PlatformColor('systemBackground') } }}
        />
        <Stack.Screen
          name="screen"
          options={{
            headerShown: false,
            presentation: 'fullScreenModal',
            animation: 'fade',
            orientation: 'all',
            autoHideHomeIndicator: true,
            statusBarHidden: true,
          }}
        />
      </Stack>
    </ThemeProvider>
  );
}
