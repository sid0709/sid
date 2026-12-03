import { useState } from 'react';
import {
  THEME_PRESETS,
  swatchGradient,
  type ThemeAppearance,
} from '../theme/palette';
import type { BrowserController } from '../state/useBrowserState';
import type { BookmarksBarVisibility, BrowserTab } from '../state/types';
import { SfIcon, SiteFavicon } from './Icons';
import { LivelySwitch } from './WindowControls';
import { StartPage } from './StartPage';

export function MockPageRenderer({
  ctrl,
  tab,
}: {
  ctrl: BrowserController;
  tab: BrowserTab;
}) {
  switch (tab.pageKind) {
    case 'start':
      return <StartPage ctrl={ctrl} tabId={tab.id} />;
    case 'github':
      return <GitHubMockPage ctrl={ctrl} tab={tab} />;
    case 'wikipedia':
      return <WikipediaMockPage />;
    case 'figma':
      return <FigmaMockPage />;
    case 'linear':
      return <LinearMockPage />;
    case 'hn':
      return <HackerNewsMockPage ctrl={ctrl} tabId={tab.id} />;
    case 'mdn':
      return <MdnMockPage />;
    case 'flights':
      return <FlightsMockPage ctrl={ctrl} />;
    case 'settings':
      return <LightweightAppearanceSettings ctrl={ctrl} />;
    case 'generic':
      return <GenericWebMockPage tab={tab} />;
    default: {
      const _never: never = tab.pageKind;
      return _never;
    }
  }
}

// Crisp GitHub landing page inspired directly by Screenshot 1!
function GitHubMockPage({ ctrl, tab }: { ctrl: BrowserController; tab: BrowserTab }) {
  const isRepo = tab.url.includes('sid-browser');
  return (
    <div style={{ width: '100%', height: '100%', overflowY: 'auto', background: '#FFFFFF', color: '#1F2328' }} className="thin-scrollbar">
      {/* Top nav */}
      <div
        style={{
          height: 64,
          padding: '0 28px',
          borderBottom: '1px solid #EAECEF',
          display: 'flex',
          alignItems: 'center',
          gap: 22,
          fontSize: 14,
        }}
      >
        <SiteFavicon kind="github" size={26} isDark={false} />
        {['Products', 'Developers', 'Businesses', 'Resources', 'Pricing'].map((item) => (
          <span key={item} style={{ fontWeight: 500, color: '#24292F' }}>
            {item}
          </span>
        ))}
        <div style={{ flex: 1 }} />
        <div
          style={{
            width: 34,
            height: 34,
            borderRadius: 8,
            border: '1px solid #D0D7DE',
            display: 'grid',
            placeItems: 'center',
            color: '#57606A',
          }}
        >
          <SfIcon name="magnifyingglass" size={14} color="#57606A" />
        </div>
        <span style={{ fontWeight: 500 }}>Sign in</span>
        <span
          style={{
            padding: '7px 14px',
            borderRadius: 8,
            background: '#111111',
            color: '#FFFFFF',
            fontWeight: 600,
            fontSize: 13.5,
          }}
        >
          Sign up
        </span>
      </div>

      {/* Hero matching Screenshot 1 */}
      <div
        style={{
          maxWidth: 780,
          margin: '0 auto',
          padding: '72px 24px 56px',
          textAlign: 'center',
          display: 'flex',
          flexDirection: 'column',
          alignItems: 'center',
          gap: 24,
        }}
      >
        <div
          style={{
            padding: '7px 14px',
            borderRadius: 999,
            border: '1px solid #E5E7EB',
            background: '#FAFAFA',
            fontSize: 13,
            fontWeight: 500,
            color: '#24292F',
          }}
        >
          {isRepo ? 'sid0709 / sid-browser · v2.75.1 (commit 4b87bf30)' : 'GitHub Universe ’26 Recap  ›'}
        </div>

        <h1 style={{ margin: 0, fontSize: 54, fontWeight: 700, letterSpacing: -1.6, lineHeight: 1.06, color: '#0D1117' }}>
          {isRepo ? 'Native Browser Chrome,\nLively Edition.' : 'Software still starts\nwith you'}
        </h1>

        <p style={{ margin: 0, fontSize: 16, color: '#57606A', maxWidth: 540, lineHeight: 1.55 }}>
          {isRepo
            ? 'Snapshot of Sid Browser 2.75.1 on Nov 23, 2026: Arc-style vertical sidebar, modernized horizontal tab strip, Workspaces, Split View, and the Lively design system.'
            : 'Build, ship, and maintain software with the tools your team already trusts.'}
        </p>

        <div style={{ display: 'flex', gap: 10, flexWrap: 'wrap', justifyContent: 'center', marginTop: 6 }}>
          <div
            style={{
              display: 'flex',
              alignItems: 'center',
              padding: 4,
              borderRadius: 10,
              border: '1px solid #D0D7DE',
              background: '#F6F8FA',
            }}
          >
            <input
              placeholder="Enter your email"
              style={{
                width: 200,
                padding: '8px 12px',
                border: 'none',
                background: 'transparent',
                outline: 'none',
                fontSize: 14,
                color: '#1F2328',
              }}
            />
            <button
              type="button"
              onClick={() => ctrl.navigateTab(tab.id, 'https://en.wikipedia.org/wiki/Sloth')}
              style={{
                padding: '9px 16px',
                borderRadius: 7,
                background: '#2DA44E',
                color: '#FFFFFF',
                fontWeight: 600,
                fontSize: 14,
              }}
            >
              Sign up for GitHub
            </button>
          </div>
          <button
            type="button"
            onClick={() => ctrl.setShowAgent(true)}
            style={{
              padding: '10px 18px',
              borderRadius: 10,
              border: '1px solid #D0D7DE',
              background: '#F6F8FA',
              fontWeight: 600,
              fontSize: 14,
              color: '#24292F',
            }}
          >
            Inspect with Sid Agent
          </button>
        </div>
      </div>

      {/* Bottom color bar accent like Screenshot 1 */}
      <div style={{ height: 4, display: 'flex', width: '100%' }}>
        <div style={{ flex: 1, background: '#3D6CF5' }} />
        <div style={{ flex: 1, background: '#30A46C' }} />
        <div style={{ flex: 1, background: '#8E4EC6' }} />
        <div style={{ flex: 1, background: '#E93D82' }} />
        <div style={{ flex: 1, background: '#2DA44E' }} />
      </div>
    </div>
  );
}

function WikipediaMockPage() {
  return (
    <div style={{ width: '100%', height: '100%', overflowY: 'auto', background: '#FFFFFF', color: '#202122', padding: '32px 44px' }} className="thin-scrollbar">
      <div style={{ maxWidth: 740, margin: '0 auto' }}>
        <div style={{ fontSize: 12, color: '#54595D', letterSpacing: 0.4, marginBottom: 6 }}>WIKIPEDIA · THE FREE ENCYCLOPEDIA</div>
        <h1 style={{ fontFamily: 'Georgia, serif', fontSize: 34, fontWeight: 400, margin: '0 0 8px', borderBottom: '1px solid #EAECF0', paddingBottom: 8 }}>
          Sloth
        </h1>
        <p style={{ fontSize: 15, lineHeight: 1.7, color: '#202122' }}>
          <strong>Sloths</strong> are a Neotropical group of xenarthran mammals constituting the suborder{' '}
          <em>Folivora</em>, including the extant arboreal tree sloths and extinct terrestrial ground sloths. Noted for their slowness of movement, tree sloths spend most of their lives hanging upside down in the trees of the tropical rainforests of South America and Central America.
        </p>
        <div style={{ display: 'grid', gridTemplateColumns: 'repeat(3, 1fr)', gap: 12, margin: '22px 0' }}>
          {[
            { k: 'Wild sleep', v: '9–10 hrs / day' },
            { k: 'Metabolism', v: '40–45% of peers' },
            { k: 'Swim speed', v: '3× faster than land' },
          ].map((stat) => (
            <div key={stat.k} style={{ padding: 14, borderRadius: 10, background: '#F8F9FA', border: '1px solid #EAECF0' }}>
              <div style={{ fontSize: 12, color: '#54595D' }}>{stat.k}</div>
              <div style={{ fontSize: 17, fontWeight: 600, marginTop: 4 }}>{stat.v}</div>
            </div>
          ))}
        </div>
        <h2 style={{ fontFamily: 'Georgia, serif', fontSize: 22, fontWeight: 400, borderBottom: '1px solid #EAECF0', paddingBottom: 4 }}>
          Ecology &amp; Behavior
        </h2>
        <p style={{ fontSize: 15, lineHeight: 1.7, color: '#202122' }}>
          Although sloths are famously deliberate on land, they are remarkably strong swimmers. Their specialized claws allow them to hang effortlessly from branches with virtually zero muscular exertion—inspiring the Sid Browser motto: <em>&ldquo;Sid will make you another sid.&rdquo;</em>
        </p>
      </div>
    </div>
  );
}

function FigmaMockPage() {
  return (
    <div style={{ width: '100%', height: '100%', background: '#1E1E1E', color: '#E5E7EB', display: 'flex', flexDirection: 'column' }}>
      <div style={{ height: 42, padding: '0 16px', background: '#2C2C2C', borderBottom: '1px solid #3C3C3C', display: 'flex', alignItems: 'center', justifyContent: 'space-between', fontSize: 12.5 }}>
        <span style={{ fontWeight: 600 }}>Lively Browser Shell v2.75 — Browser Chrome Spec</span>
        <span style={{ color: '#9CA3AF' }}>100%</span>
      </div>
      <div style={{ flex: 1, display: 'grid', placeItems: 'center', padding: 32, backgroundImage: 'radial-gradient(rgba(255,255,255,0.06) 1px, transparent 1px)', backgroundSize: '18px 18px' }}>
        <div style={{ maxWidth: 620, width: '100%', padding: 24, borderRadius: 14, background: '#2A2A2F', border: '1px solid #3A3A40', boxShadow: '0 20px 60px rgba(0,0,0,0.45)' }}>
          <div style={{ fontSize: 11, fontWeight: 700, letterSpacing: 1.2, color: '#8FAAFF', marginBottom: 8 }}>FRAME · LIVELY TOKENS (2.75.1)</div>
          <div style={{ display: 'grid', gridTemplateColumns: 'repeat(3, 1fr)', gap: 10 }}>
            {[
              { name: 'Tab Row', spec: '44 pt · pills 34 pt · r12' },
              { name: 'Page Bar', spec: '56 pt · pill 44 pt · max 640' },
              { name: 'Bookmarks', spec: '38 pt · chips 28 pt · gap 6' },
              { name: 'Sidebar', spec: '248 pt (200–360) · r10 rows' },
              { name: 'Agent Card', spec: '340 pt (280–640) · full H' },
              { name: 'Page Card', spec: 'r14 · 1px hairline · flat' },
            ].map((item) => (
              <div key={item.name} style={{ padding: 12, borderRadius: 10, background: '#222226', border: '1px solid #36363C' }}>
                <div style={{ fontSize: 13, fontWeight: 600, color: '#F4F4F5' }}>{item.name}</div>
                <div style={{ fontSize: 11.5, color: '#A1A1AA', marginTop: 4 }}>{item.spec}</div>
              </div>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}

function LinearMockPage() {
  return (
    <div style={{ width: '100%', height: '100%', overflowY: 'auto', background: '#111216', color: '#EEEEF0', padding: '28px 36px' }} className="thin-scrollbar">
      <div style={{ maxWidth: 720, margin: '0 auto' }}>
        <div style={{ fontSize: 12, color: '#8A8F98', marginBottom: 8 }}>SID / SID-266</div>
        <h1 style={{ margin: '0 0 12px', fontSize: 24, fontWeight: 600 }}>Lively Browser Chrome, Workspaces &amp; Bookmark Bar Polish</h1>
        <div style={{ display: 'flex', gap: 8, marginBottom: 22 }}>
          <span style={{ padding: '4px 10px', borderRadius: 999, background: 'rgba(134,209,164,0.16)', color: '#86D1A4', fontSize: 12, fontWeight: 600 }}>Done · v2.75.1</span>
          <span style={{ padding: '4px 10px', borderRadius: 999, background: 'rgba(143,170,255,0.16)', color: '#8FAAFF', fontSize: 12, fontWeight: 600 }}>Lively UI</span>
        </div>
        <div style={{ padding: 16, borderRadius: 12, background: '#18191F', border: '1px solid #262830', fontSize: 13.5, lineHeight: 1.65, color: '#C5C8D0' }}>
          Unified every surface onto Lively: warm neutral canvas, solid raised popovers with macOS carets, capsule address bar with embedded Ask ⌘K button, Workspaces (#197), Split View, and 3-way Bookmarks bar visibility.
        </div>
      </div>
    </div>
  );
}

function HackerNewsMockPage({ ctrl, tabId }: { ctrl: BrowserController; tabId: string }) {
  const stories = [
    { title: 'Show HN: Building a Native Browser Shell over CEF with Lively Design Tokens', host: 'github.com/sid0709/sid-browser', pts: 412, url: 'https://github.com/sid0709/sid-browser' },
    { title: 'Why Arc-style Vertical Tabs and Workspaces Change How You Manage 80 Tabs', host: 'figma.com', pts: 286, url: 'https://figma.com/design/sid-lively-275/Browser-Chrome' },
    { title: 'Designing WCAG 4.5:1 Adaptive Palettes for Tinted Window Canvases', host: 'developer.mozilla.org', pts: 194, url: 'https://developer.mozilla.org/en-US/docs/Web/CSS/box-shadow' },
    { title: 'Sloth – Nature’s Original Low-Power Scheduling Algorithm', host: 'en.wikipedia.org', pts: 158, url: 'https://en.wikipedia.org/wiki/Sloth' },
  ];
  return (
    <div style={{ width: '100%', height: '100%', overflowY: 'auto', background: '#F6F6EF', color: '#111111', padding: '16px 24px' }} className="thin-scrollbar">
      <div style={{ maxWidth: 820, margin: '0 auto' }}>
        <div style={{ background: '#FF6600', padding: '5px 10px', fontWeight: 700, fontSize: 14, color: '#000', marginBottom: 14 }}>
          Hacker News
        </div>
        {stories.map((s, i) => (
          <div key={s.title} style={{ padding: '7px 0', borderBottom: '1px solid rgba(0,0,0,0.06)' }}>
            <button
              type="button"
              onClick={() => ctrl.navigateTab(tabId, s.url)}
              style={{ textAlign: 'left', fontSize: 14, fontWeight: 500, color: '#111' }}
            >
              {i + 1}. {s.title}{' '}
              <span style={{ fontSize: 12, color: '#666', fontWeight: 400 }}>({s.host})</span>
            </button>
            <div style={{ fontSize: 11.5, color: '#666', paddingLeft: 18, marginTop: 2 }}>
              {s.pts} points · 3 hours ago · 94 comments
            </div>
          </div>
        ))}
      </div>
    </div>
  );
}

function MdnMockPage() {
  return (
    <div style={{ width: '100%', height: '100%', overflowY: 'auto', background: '#1B1B1B', color: '#ECECEC', padding: '28px 40px' }} className="thin-scrollbar">
      <div style={{ maxWidth: 740, margin: '0 auto' }}>
        <div style={{ fontSize: 12, color: '#8CB4FF', fontWeight: 600 }}>MDN Web Docs · CSS</div>
        <h1 style={{ fontSize: 30, margin: '6px 0 14px' }}>box-shadow &amp; Elevation Lifts</h1>
        <p style={{ fontSize: 14.5, lineHeight: 1.65, color: '#C9C9CE' }}>
          Lively pairs a tight edge shadow with a wide ambient shadow so floating chrome elements—active tabs, the 44px address pill, and the agent card—separate crisply from the tinted canvas without heavy borders.
        </p>
        <pre
          style={{
            padding: 16,
            borderRadius: 10,
            background: '#111114',
            border: '1px solid #2E2E34',
            fontSize: 12.5,
            overflowX: 'auto',
            color: '#9CDCFE',
          }}
        >
{`/* Lively tabLift (light) */
box-shadow: 0 1px 2px rgba(0,0,0,0.06), 0 2px 8px rgba(0,0,0,0.07);

/* Lively addressLift hover / decisionLift (light) */
box-shadow: 0 2px 4px rgba(0,0,0,0.08), 0 8px 22px rgba(0,0,0,0.10);`}
        </pre>
      </div>
    </div>
  );
}

function FlightsMockPage({ ctrl }: { ctrl: BrowserController }) {
  return (
    <div style={{ width: '100%', height: '100%', overflowY: 'auto', background: '#F8FAFC', color: '#0F172A', padding: '32px 36px' }} className="thin-scrollbar">
      <div style={{ maxWidth: 680, margin: '0 auto', display: 'flex', flexDirection: 'column', gap: 16 }}>
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
          <span style={{ fontWeight: 800, fontSize: 18, color: '#0284C7' }}>Skyways</span>
          <span style={{ fontSize: 12.5, color: '#64748B' }}>Checkout · Step 2 of 2</span>
        </div>
        <div style={{ padding: 20, borderRadius: 14, background: '#FFFFFF', border: '1px solid #E2E8F0' }}>
          <div style={{ fontSize: 12, fontWeight: 600, color: '#0284C7' }}>NONSTOP · FLIGHT NH 7</div>
          <div style={{ fontSize: 22, fontWeight: 700, marginTop: 4 }}>San Francisco (SFO) → Tokyo Narita (NRT)</div>
          <div style={{ fontSize: 13.5, color: '#475569', marginTop: 6 }}>12:10 PM – 4:25 PM (+1) · Seat 14A (Window) · $842</div>
          <div style={{ marginTop: 18, display: 'flex', gap: 10 }}>
            <button
              type="button"
              onClick={() => {
                ctrl.setShowAgent(true);
                ctrl.setAgentDemoScenario('needs_ok');
              }}
              style={{
                padding: '10px 18px',
                borderRadius: 999,
                background: '#3D6CF5',
                color: '#FFFFFF',
                fontWeight: 600,
                fontSize: 13.5,
              }}
            >
              Simulate Sid &ldquo;Needs your OK&rdquo; Hold
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}

function GenericWebMockPage({ tab }: { tab: BrowserTab }) {
  return (
    <div style={{ width: '100%', height: '100%', display: 'grid', placeItems: 'center', background: '#18181C', color: '#E5E7EB', padding: 32 }}>
      <div style={{ textAlign: 'center', maxWidth: 460 }}>
        <div style={{ fontSize: 22, fontWeight: 600, marginBottom: 8 }}>{tab.title}</div>
        <div style={{ fontSize: 13, color: '#9CA3AF' }}>{tab.url}</div>
      </div>
    </div>
  );
}

// Lightweight Appearance settings page (keeps Settings minimal per user instruction, while letting ThemePicker work cleanly!)
function LightweightAppearanceSettings({ ctrl }: { ctrl: BrowserController }) {
  const { palette, themeSettings } = ctrl;
  const [selectedStop, setSelectedStop] = useState(0);

  return (
    <div
      className="thin-scrollbar"
      style={{
        width: '100%',
        height: '100%',
        overflowY: 'auto',
        background: palette.canvasCss,
        padding: '32px 36px',
        color: palette.ink,
      }}
    >
      <div style={{ maxWidth: 640, margin: '0 auto', display: 'flex', flexDirection: 'column', gap: 22 }}>
        <div>
          <div style={{ fontSize: 26, fontWeight: 700, letterSpacing: -0.5 }}>Appearance</div>
          <div style={{ fontSize: 13.5, color: palette.inkSecondary, marginTop: 4 }}>
            How Sid 2.75.1 looks: its theme tint, tab layout, and bookmarks bar.
          </div>
        </div>

        {/* Theme card with all 9 presets + light/dark toggle */}
        <div
          style={{
            padding: 18,
            borderRadius: 14,
            background: palette.raised,
            border: `1px solid ${palette.cardLine}`,
            boxShadow: palette.tabLift,
            display: 'flex',
            flexDirection: 'column',
            gap: 16,
          }}
        >
          <div style={{ fontSize: 14, fontWeight: 600 }}>Theme Presets (Lively)</div>
          <div style={{ display: 'flex', gap: 10, flexWrap: 'wrap' }}>
            {THEME_PRESETS.map((preset) => {
              const active =
                !ctrl.isIncognito &&
                preset.settings.flat === themeSettings.flat &&
                preset.settings.colors[0]?.hue === themeSettings.colors[0]?.hue;
              return (
                <button
                  key={preset.id}
                  type="button"
                  onClick={() => {
                    ctrl.applyPreset(preset.id);
                    setSelectedStop(0);
                  }}
                  style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', gap: 5 }}
                >
                  <span
                    style={{
                      width: 30,
                      height: 30,
                      borderRadius: '50%',
                      padding: 3,
                      border: active ? `2px solid ${palette.accent}` : '2px solid transparent',
                      display: 'grid',
                      placeItems: 'center',
                    }}
                  >
                    <span
                      style={{
                        width: 22,
                        height: 22,
                        borderRadius: '50%',
                        background: swatchGradient(preset.settings),
                        border: `1px solid ${palette.cardLine}`,
                      }}
                    />
                  </span>
                  <span style={{ fontSize: 11, color: palette.inkSecondary }}>{preset.name}</span>
                </button>
              );
            })}
          </div>

          <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
            <span style={{ fontSize: 13.5, fontWeight: 500 }}>Mode</span>
            <div style={{ display: 'inline-flex', padding: 3, borderRadius: 999, background: palette.track, gap: 2 }}>
              {(['light', 'dark'] as ThemeAppearance[]).map((m) => {
                const on = (m === 'dark') === ctrl.isDark;
                return (
                  <button
                    key={m}
                    type="button"
                    onClick={() => ctrl.setAppearance(m)}
                    style={{
                      height: 28,
                      padding: '0 14px',
                      borderRadius: 999,
                      background: on ? palette.thumb : 'transparent',
                      boxShadow: on ? palette.tabLift : 'none',
                      color: on ? palette.ink : palette.inkSecondary,
                      fontSize: 12.5,
                      fontWeight: on ? 600 : 500,
                      textTransform: 'capitalize',
                    }}
                  >
                    {m}
                  </button>
                );
              })}
            </div>
          </div>

          {/* Interactive 2D Hue/Saturation tint pad (ThemePicker.swift) */}
          <div
            onClick={(e) => {
              const rect = e.currentTarget.getBoundingClientRect();
              const hue = Math.min(1, Math.max(0, (e.clientX - rect.left) / rect.width));
              const saturation = Math.min(1, Math.max(0, 1 - (e.clientY - rect.top) / rect.height));
              const next = [...themeSettings.colors];
              next[selectedStop] = { hue, saturation };
              ctrl.updateThemeColors(next);
            }}
            style={{
              position: 'relative',
              height: 116,
              borderRadius: 12,
              cursor: 'crosshair',
              background:
                'linear-gradient(to bottom, rgba(255,255,255,0), rgba(255,255,255,0.92)), linear-gradient(to right, #ef5350, #ffa726, #ffee58, #66bb6a, #26c6da, #42a5f5, #7e57c2, #ec407a, #ef5350)',
            }}
          >
            {themeSettings.colors.map((stop, idx) => (
              <span
                key={idx}
                onClick={(e) => {
                  e.stopPropagation();
                  setSelectedStop(idx);
                }}
                style={{
                  position: 'absolute',
                  left: `${stop.hue * 100}%`,
                  top: `${(1 - stop.saturation) * 100}%`,
                  transform: 'translate(-50%, -50%)',
                  width: 20,
                  height: 20,
                  borderRadius: '50%',
                  border: '3px solid #FFFFFF',
                  background: `hsl(${Math.round(stop.hue * 360)} ${Math.round(stop.saturation * 85)}% 58%)`,
                  boxShadow: '0 2px 6px rgba(0,0,0,0.3)',
                }}
              />
            ))}
          </div>
        </div>

        {/* Layout & Bars card */}
        <div
          style={{
            padding: 18,
            borderRadius: 14,
            background: palette.raised,
            border: `1px solid ${palette.cardLine}`,
            boxShadow: palette.tabLift,
            display: 'flex',
            flexDirection: 'column',
            gap: 14,
          }}
        >
          <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
            <div>
              <div style={{ fontSize: 14, fontWeight: 600 }}>Tab layout</div>
              <div style={{ fontSize: 12.5, color: palette.inkSecondary }}>Arc-style sidebar or horizontal tabs across the top</div>
            </div>
            <div style={{ display: 'inline-flex', padding: 3, borderRadius: 999, background: palette.track, gap: 2 }}>
              {[
                { label: 'Sidebar', val: true },
                { label: 'Top', val: false },
              ].map((opt) => {
                const on = ctrl.verticalLayout === opt.val;
                return (
                  <button
                    key={opt.label}
                    type="button"
                    onClick={() => ctrl.setVerticalLayout(opt.val)}
                    style={{
                      height: 28,
                      padding: '0 14px',
                      borderRadius: 999,
                      background: on ? palette.thumb : 'transparent',
                      boxShadow: on ? palette.tabLift : 'none',
                      color: on ? palette.ink : palette.inkSecondary,
                      fontSize: 12.5,
                      fontWeight: on ? 600 : 500,
                    }}
                  >
                    {opt.label}
                  </button>
                );
              })}
            </div>
          </div>

          <div style={{ height: 1, background: palette.hairline }} />

          <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
            <div>
              <div style={{ fontSize: 14, fontWeight: 600 }}>Bookmarks bar</div>
              <div style={{ fontSize: 12.5, color: palette.inkSecondary }}>Three-way visibility (⇧⌘B)</div>
            </div>
            <select
              value={ctrl.bookmarksBarVisibility}
              onChange={(e) => ctrl.setBookmarksBarVisibility(e.target.value as BookmarksBarVisibility)}
              style={{
                height: 34,
                padding: '0 10px',
                borderRadius: 10,
                background: palette.card,
                border: `1px solid ${palette.controlLine}`,
                color: palette.ink,
                fontSize: 13,
              }}
            >
              <option value="alwaysShow">Always Show</option>
              <option value="onlyOnStartPage">Only Show on Start Page</option>
              <option value="alwaysHide">Always Hide</option>
            </select>
          </div>

          <div style={{ height: 1, background: palette.hairline }} />

          <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
            <div>
              <div style={{ fontSize: 14, fontWeight: 600 }}>Show Home button</div>
              <div style={{ fontSize: 12.5, color: palette.inkSecondary }}>Adds the Home button beside Reload</div>
            </div>
            <LivelySwitch checked={ctrl.showHomeButton} onChange={ctrl.setShowHomeButton} palette={palette} />
          </div>
        </div>
      </div>
    </div>
  );
}
