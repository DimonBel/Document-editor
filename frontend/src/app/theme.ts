import type { ThemeConfig } from 'antd';

/**
 * Shared warm, compact Ant Design theme for every screen.
 * Spruce primary, ivory neutral surfaces, restrained radii and density.
 */
export const appTheme: ThemeConfig = {
  token: {
    colorPrimary: '#2f5d4a',
    colorInfo: '#2f5d4a',
    colorLink: '#2f5d4a',
    colorSuccess: '#3f7d5a',
    colorWarning: '#a16207',
    colorError: '#b42318',
    colorText: '#1c1917',
    colorTextSecondary: '#6b655e',
    colorTextTertiary: '#8a837a',
    colorBgBase: '#fbfaf7',
    colorBgContainer: '#fffdfa',
    colorBgElevated: '#fffdfa',
    colorBorder: '#ded8ce',
    colorBorderSecondary: '#ebe6dd',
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
      itemSelectedBg: '#e9e4da',
      itemSelectedColor: '#1c1917',
      itemHoverBg: '#efebe3',
      itemBorderRadius: 6,
      itemHeight: 36,
      iconSize: 15,
      itemMarginInline: 8,
      itemMarginBlock: 2,
    },
    Card: {
      headerBg: 'transparent',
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
      contentBg: '#fffdfa',
      headerBg: '#fffdfa',
    },
  },
};
