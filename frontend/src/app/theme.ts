import { theme, type ThemeConfig } from 'antd';
import { palettes, type ColorScheme } from './palette';

/**
 * Shared warm, compact Ant Design theme for every screen.
 * Spruce primary, ivory neutral surfaces, restrained radii and density.
 */
export function appTheme(scheme: ColorScheme): ThemeConfig {
  const color = palettes[scheme];
  // White text on the primary colour must stay readable in both themes.
  const primary = scheme === 'dark' ? '#3f7a62' : color['brand-600'];
  return {
    algorithm: scheme === 'dark' ? theme.darkAlgorithm : theme.defaultAlgorithm,
    token: {
      colorPrimary: primary,
      colorInfo: primary,
      colorLink: color['brand-600'],
      colorSuccess: color['success-500'],
      colorWarning: color['warning-500'],
      colorError: color.error,
      colorText: color['neutral-900'],
      colorTextSecondary: color['neutral-600'],
      colorTextTertiary: color['neutral-500'],
      colorTextDescription: color['neutral-500'],
      colorTextPlaceholder: color['neutral-500'],
      colorBgBase: color.bg,
      colorBgContainer: color.surface,
      colorBgElevated: color.surface,
      colorBorder: color['neutral-300'],
      colorBorderSecondary: color['neutral-200'],
      borderRadius: 6,
      borderRadiusLG: 8,
      borderRadiusSM: 4,
      controlHeight: 34,
      fontSize: 13,
      fontFamily: "-apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif",
      boxShadowSecondary: '0 8px 24px rgba(41, 37, 30, 0.10)',
    },
    components: {
      Button: {
        primaryShadow: 'none',
        defaultShadow: 'none',
        fontWeight: 500,
      },
      Menu: {
        itemBg: 'transparent',
        itemSelectedBg: color['menu-selected'],
        itemSelectedColor: color['neutral-900'],
        itemHoverBg: color['menu-hover'],
        itemBorderRadius: 6,
        itemHeight: 36,
        iconSize: 15,
        itemMarginInline: 8,
        itemMarginBlock: 2,
      },
      Card: {
        headerBg: 'transparent',
      },
      Layout: {
        bodyBg: color.bg,
        siderBg: color.sidebar,
        lightSiderBg: color.sidebar,
      },
      Input: {
        activeShadow: '0 0 0 2px rgba(47, 93, 74, 0.12)',
      },
      Tabs: {
        titleFontSize: 12,
        horizontalItemGutter: 16,
        horizontalItemPadding: '6px 0',
      },
      Modal: {
        contentBg: color.surface,
        headerBg: color.surface,
      },
    },
  };
}
