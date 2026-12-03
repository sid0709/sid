// Exact port of Palette, ThemePreset, WorkspaceColor, ProfileColor, and RGB math from Sid Browser 2.75.1 (ThemeStore.swift, Theme.swift, Workspaces.swift, Profiles.swift)

export interface RGB {
  r: number; // 0..1
  g: number; // 0..1
  b: number; // 0..1
}

export function rgbFromHex(hex: number): RGB {
  return {
    r: ((hex >> 16) & 0xff) / 255,
    g: ((hex >> 8) & 0xff) / 255,
    b: (hex & 0xff) / 255,
  };
}

export function rgbFromHsl(h: number, s: number, l: number): RGB {
  const c = (1 - Math.abs(2 * l - 1)) * s;
  const hp = (((h % 1) + 1) % 1) * 6;
  const x = c * (1 - Math.abs((hp % 2) - 1));
  let r1 = 0;
  let g1 = 0;
  let b1 = 0;
  if (hp < 1) {
    r1 = c;
    g1 = x;
  } else if (hp < 2) {
    r1 = x;
    g1 = c;
  } else if (hp < 3) {
    g1 = c;
    b1 = x;
  } else if (hp < 4) {
    g1 = x;
    b1 = c;
  } else if (hp < 5) {
    r1 = x;
    b1 = c;
  } else {
    r1 = c;
    b1 = x;
  }
  const m = l - c / 2;
  return { r: r1 + m, g: g1 + m, b: b1 + m };
}

export function rgbToCss(c: RGB, alpha = 1): string {
  const r = Math.round(Math.min(1, Math.max(0, c.r)) * 255);
  const g = Math.round(Math.min(1, Math.max(0, c.g)) * 255);
  const b = Math.round(Math.min(1, Math.max(0, c.b)) * 255);
  return alpha >= 1 ? `rgb(${r}, ${g}, ${b})` : `rgba(${r}, ${g}, ${b}, ${alpha})`;
}

export function mixRgb(a: RGB, b: RGB, amount: number): RGB {
  return {
    r: a.r + (b.r - a.r) * amount,
    g: a.g + (b.g - a.g) * amount,
    b: a.b + (b.b - a.b) * amount,
  };
}

function channelLuminance(v: number): number {
  return v <= 0.03928 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4);
}

export function relativeLuminance(c: RGB): number {
  return 0.2126 * channelLuminance(c.r) + 0.7152 * channelLuminance(c.g) + 0.0722 * channelLuminance(c.b);
}

export function readableTextOnHex(hex: string): string {
  const clean = hex.replace('#', '');
  const num = parseInt(clean, 16);
  const lum = relativeLuminance(rgbFromHex(num));
  return 1.05 / (lum + 0.05) >= 3 ? '#FFFFFF' : '#222222';
}

export type WorkspaceColorKey =
  | 'violet'
  | 'blue'
  | 'teal'
  | 'green'
  | 'amber'
  | 'orange'
  | 'red'
  | 'graphite';

export const WORKSPACE_COLORS: Record<WorkspaceColorKey, { name: string; hex: string; rgb: RGB }> = {
  violet: { name: 'Violet', hex: '#7A5AF8', rgb: rgbFromHex(0x7a5af8) },
  blue: { name: 'Blue', hex: '#3D6CF5', rgb: rgbFromHex(0x3d6cf5) },
  teal: { name: 'Teal', hex: '#0B7A6F', rgb: rgbFromHex(0x0b7a6f) },
  green: { name: 'Green', hex: '#2F855A', rgb: rgbFromHex(0x2f855a) },
  amber: { name: 'Amber', hex: '#B7791F', rgb: rgbFromHex(0xb7791f) },
  orange: { name: 'Orange', hex: '#C2410C', rgb: rgbFromHex(0xc2410c) },
  red: { name: 'Red', hex: '#C53030', rgb: rgbFromHex(0xc53030) },
  graphite: { name: 'Graphite', hex: '#4A4A4A', rgb: rgbFromHex(0x4a4a4a) },
};

export const WORKSPACE_COLOR_ORDER: WorkspaceColorKey[] = [
  'violet',
  'blue',
  'teal',
  'green',
  'amber',
  'orange',
  'red',
  'graphite',
];

export const GROUP_COLORS: Array<{ id: string; name: string; hex: string }> = [
  { id: 'red', name: 'Red', hex: '#E5484D' },
  { id: 'orange', name: 'Orange', hex: '#F76B15' },
  { id: 'yellow', name: 'Yellow', hex: '#F5C400' },
  { id: 'green', name: 'Green', hex: '#30A46C' },
  { id: 'blue', name: 'Blue', hex: '#3D6CF5' },
  { id: 'purple', name: 'Purple', hex: '#8E4EC6' },
  { id: 'pink', name: 'Pink', hex: '#E93D82' },
];

export const PROFILE_COLORS: Array<{ name: string; hex: string }> = [
  { name: 'Blue', hex: '#4285F4' },
  { name: 'Purple', hex: '#8C5CF5' },
  { name: 'Pink', hex: '#ED599E' },
  { name: 'Red', hex: '#E64D45' },
  { name: 'Orange', hex: '#F58C33' },
  { name: 'Yellow', hex: '#EDB829' },
  { name: 'Green', hex: '#40B366' },
  { name: 'Teal', hex: '#29ABB3' },
  { name: 'Gray', hex: '#808794' },
];

export interface ThemeColorStop {
  hue: number; // 0..1
  saturation: number; // 0..1
}

export type ThemeAppearance = 'system' | 'light' | 'dark';

export interface ThemeSettings {
  colors: ThemeColorStop[];
  appearance: ThemeAppearance;
  flat: boolean;
}

export interface ThemePreset {
  id: string;
  name: string;
  settings: ThemeSettings;
}

function makePreset(
  name: string,
  colors: Array<[number, number]>,
  appearance: ThemeAppearance = 'system',
): ThemePreset {
  return {
    id: name.toLowerCase(),
    name,
    settings: {
      colors: colors.map(([deg, sat]) => ({ hue: deg / 360, saturation: sat })),
      appearance,
      flat: false,
    },
  };
}

export const INCOGNITO_THEME: ThemeSettings = {
  colors: [{ hue: 0.68, saturation: 0.18 }],
  appearance: 'dark',
  flat: false,
};

export const THEME_PRESETS: ThemePreset[] = [
  {
    id: 'sid',
    name: 'Sid',
    settings: {
      colors: [{ hue: 0.62, saturation: 0.3 }],
      appearance: 'system',
      flat: true,
    },
  },
  makePreset('Sunset', [
    [14, 0.85],
    [328, 0.7],
    [252, 0.65],
  ]),
  makePreset('Chestnut', [[28, 0.55]]),
  makePreset('Mist', [[205, 0.6]]),
  makePreset('Sage', [[110, 0.3]]),
  makePreset('Lilac', [[270, 0.5]]),
  makePreset('Rose', [[345, 0.6]]),
  makePreset('Graphite', [[220, 0.08]], 'dark'),
  makePreset(
    'Midnight',
    [
      [230, 0.6],
      [262, 0.5],
    ],
    'dark',
  ),
];

export interface Palette {
  isDark: boolean;
  canvasStops: string[];
  canvasCss: string;
  ink: string;
  inkSecondary: string;
  inkTertiary: string;
  card: string;
  raised: string;
  selection: string;
  hover: string;
  pressed: string;
  hairline: string;
  outline: string;
  cardLine: string;
  controlLine: string;
  wash: string;
  track: string;
  thumb: string;
  accent: string;
  accentRgb: RGB;
  accentFill: string;
  onAccentFill: string;
  onAccent: string;
  corona: string;
  mint: string;
  amber: string;
  amberRgb: RGB;
  composerFill: string;
  composerLine: string;
  // Shadow lifts matching Theme.swift + docs/design-system.md
  tabLift: string;
  addressLiftRest: string;
  addressLiftHover: string;
  decisionLift: string;
  panelLift: string;
  buttonLiftAccent: string;
  buttonLiftInk: string;
  popoverShadow: string;
  tint: (opacity: number) => string;
  workspaceWashOpacity: number;
}

function readableStep(start: RGB, toward: RGB, grounds: RGB[]): RGB {
  const floors = grounds.map(relativeLuminance);
  for (let step = 0; step <= 100; step += 1) {
    const candidate = mixRgb(start, toward, step / 100);
    const lit = relativeLuminance(candidate);
    const ok = floors.every((floor) => (Math.max(lit, floor) + 0.05) / (Math.min(lit, floor) + 0.05) >= 4.5);
    if (ok) return candidate;
  }
  return toward;
}

export function computePalette(theme: ThemeSettings, dark: boolean): Palette {
  const ground = rgbFromHex(dark ? 0x161618 : 0xf7f7f7);
  const canvasRgbs: RGB[] =
    theme.flat || theme.colors.length === 0
      ? [ground]
      : theme.colors.map((stop) => {
          const strength = dark ? 0.08 : 0.06;
          const sat = Math.min(Math.max(stop.saturation, 0.3), 0.9);
          return mixRgb(ground, rgbFromHsl(stop.hue, sat, dark ? 0.55 : 0.5), strength);
        });

  const canvasStops = canvasRgbs.map((c) => rgbToCss(c));
  const canvasCss =
    canvasStops.length === 1
      ? canvasStops[0]
      : `linear-gradient(135deg, ${canvasStops.join(', ')})`;

  const inkRGB = rgbFromHex(dark ? 0xf4f4f5 : 0x222222);
  const plateRGB = rgbFromHex(dark ? 0x222226 : 0xffffff);
  const raisedRGB = rgbFromHex(dark ? 0x2a2a2f : 0xffffff);
  const selectionRGB = rgbFromHex(dark ? 0x2a2a2f : 0xffffff);
  const hoverRGB = rgbFromHex(dark ? 0x26262b : 0xebebeb);

  const washStrength = dark ? 0.07 : 0.04;
  const grounds: RGB[] = [...canvasRgbs];
  for (const stop of canvasRgbs) {
    for (const key of WORKSPACE_COLOR_ORDER) {
      grounds.push(mixRgb(stop, WORKSPACE_COLORS[key].rgb, washStrength));
    }
  }
  grounds.push(plateRGB, raisedRGB, selectionRGB, hoverRGB);

  const tertiaryRGB = readableStep(rgbFromHex(dark ? 0x8e8e96 : 0x717171), inkRGB, grounds);
  const secondaryRaw = rgbFromHex(dark ? 0xa1a1aa : 0x6a6a6a);
  const secondaryWeaker = dark
    ? relativeLuminance(secondaryRaw) < relativeLuminance(tertiaryRGB)
    : relativeLuminance(secondaryRaw) > relativeLuminance(tertiaryRGB);
  const secondaryRGB = secondaryWeaker ? tertiaryRGB : secondaryRaw;

  const accentRGB = rgbFromHex(dark ? 0x8faaff : 0x3d6cf5);
  const accentFillRGB = rgbFromHex(0x3d6cf5);
  const amberRGB = rgbFromHex(dark ? 0xf2b866 : 0x9a5b00);

  return {
    isDark: dark,
    canvasStops,
    canvasCss,
    ink: rgbToCss(inkRGB),
    inkSecondary: rgbToCss(secondaryRGB),
    inkTertiary: rgbToCss(tertiaryRGB),
    card: rgbToCss(plateRGB),
    raised: rgbToCss(raisedRGB),
    selection: rgbToCss(selectionRGB),
    hover: rgbToCss(hoverRGB),
    pressed: dark ? '#303035' : '#DDDDDD',
    hairline: dark ? '#2E2E33' : '#EBEBEB',
    outline: dark ? '#36363C' : '#DDDDDD',
    cardLine: dark ? '#3A3A40' : '#EBEBEB',
    controlLine: dark ? '#46464D' : '#DDDDDD',
    wash: dark ? '#3A3A40' : '#F2F2F2',
    track: dark ? '#2E2E33' : '#F2F2F2',
    thumb: dark ? '#46464D' : '#FFFFFF',
    accent: rgbToCss(accentRGB),
    accentRgb: accentRGB,
    accentFill: rgbToCss(accentFillRGB),
    onAccentFill: '#FFFFFF',
    onAccent: dark ? '#161618' : '#FFFFFF',
    corona: rgbToCss(accentRGB),
    mint: dark ? '#86D1A4' : '#1F7A4C',
    amber: rgbToCss(amberRGB),
    amberRgb: amberRGB,
    composerFill: dark ? '#303035' : '#FFFFFF',
    composerLine: dark ? '#46464D' : '#DDDDDD',
    tabLift: dark
      ? '0 1px 2px rgba(0,0,0,0.50), 0 2px 10px rgba(0,0,0,0.35)'
      : '0 1px 2px rgba(0,0,0,0.06), 0 2px 8px rgba(0,0,0,0.07)',
    addressLiftRest: dark
      ? '0 1px 2px rgba(0,0,0,0.50), 0 4px 14px rgba(0,0,0,0.35)'
      : '0 1px 2px rgba(0,0,0,0.08), 0 4px 12px rgba(0,0,0,0.05)',
    addressLiftHover: dark
      ? '0 2px 4px rgba(0,0,0,0.50), 0 8px 24px rgba(0,0,0,0.45)'
      : '0 2px 4px rgba(0,0,0,0.08), 0 8px 22px rgba(0,0,0,0.10)',
    decisionLift: dark
      ? '0 2px 4px rgba(0,0,0,0.50), 0 8px 24px rgba(0,0,0,0.45)'
      : '0 2px 4px rgba(0,0,0,0.08), 0 8px 22px rgba(0,0,0,0.10)',
    panelLift: dark
      ? '0 1px 2px rgba(0,0,0,0.50), 0 8px 24px rgba(0,0,0,0.45)'
      : '0 1px 2px rgba(0,0,0,0.04), 0 6px 16px rgba(0,0,0,0.12)',
    buttonLiftAccent: dark
      ? '0 1px 2px rgba(0,0,0,0.40), 0 3px 8px rgba(61,108,245,0.35)'
      : '0 1px 2px rgba(0,0,0,0.10), 0 3px 8px rgba(61,108,245,0.30)',
    buttonLiftInk: dark
      ? '0 1px 2px rgba(0,0,0,0.40), 0 3px 8px rgba(0,0,0,0.23)'
      : '0 1px 2px rgba(0,0,0,0.10), 0 3px 8px rgba(0,0,0,0.18)',
    popoverShadow: dark
      ? '0 12px 36px rgba(0,0,0,0.55), 0 2px 8px rgba(0,0,0,0.35)'
      : '0 12px 32px rgba(0,0,0,0.14), 0 2px 6px rgba(0,0,0,0.06)',
    tint: (opacity: number) => rgbToCss(accentRGB, Math.min(1, dark ? opacity * 1.4 : opacity)),
    workspaceWashOpacity: washStrength,
  };
}

export function swatchGradient(settings: ThemeSettings): string {
  const dark = settings.appearance === 'dark';
  const stops = settings.colors.map((color) => {
    const sat = Math.max(color.saturation, 0.15) * (dark ? 0.6 : 0.9);
    const light = dark ? 0.24 : 0.78;
    return rgbToCss(rgbFromHsl(color.hue, sat, light));
  });
  if (stops.length <= 1) return stops[0] ?? '#6688DD';
  return `linear-gradient(135deg, ${stops.join(', ')})`;
}
