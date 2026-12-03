import { useState } from 'react';
import type { Palette } from '../theme/palette';
import { AGENT_SIZING, GUTTER, MOTION, RADIUS } from '../theme/tokens';
import { getHostOfUrl, type BrowserController } from '../state/useBrowserState';
import { SfIcon, SidGlyph, type SfIconName } from './Icons';
import { ChromeIconButton, ColumnResizeHandle, LivelyRadioMark, PopoverShell } from './WindowControls';

const EMPTY_SUGGESTIONS: Array<{ icon: SfIconName; text: string }> = [
  { icon: 'magnifyingglass', text: 'Find the best-reviewed option on this page and say why' },
  { icon: 'square.and.pencil', text: 'Fill in this form with placeholder details, and stop before sending it' },
  { icon: 'list.bullet', text: 'Collect the key facts on this page into a short list' },
];

// Exact 2.75.1 Agent Panel shell (ChatSidebar.swift + agent-panel.webp)
// Lightweight interactive conversation for chrome integration & layout research.
export function AgentPanel({ ctrl }: { ctrl: BrowserController }) {
  const { palette, activeTab, agentMessages, agentStatus, agentElapsedSec } = ctrl;
  const [composerHover, setComposerHover] = useState(false);
  const [composerFocused, setComposerFocused] = useState(false);
  const [openMenu, setOpenMenu] = useState<'none' | 'options' | 'autonomy' | 'model'>('none');

  const isWorking = agentStatus === 'working';
  const isNeedsOk = agentStatus === 'needs_ok';
  const running = isWorking || isNeedsOk;
  const canSend = ctrl.agentDraft.trim().length > 0;
  const host = getHostOfUrl(activeTab.url);
  const shortModel = ctrl.agentModel.split('/').pop() ?? ctrl.agentModel;

  return (
    <div
      style={{
        paddingTop: GUTTER,
        paddingRight: GUTTER,
        paddingBottom: GUTTER,
        height: '100%',
        position: 'relative',
        flexShrink: 0,
      }}
    >
      {/* Drag handle on leading edge (280–640px) */}
      <ColumnResizeHandle
        widens={-1}
        min={AGENT_SIZING.minWidth}
        max={AGENT_SIZING.maxWidth}
        currentWidth={ctrl.agentWidth}
        onChangeWidth={ctrl.setAgentWidth}
        style={{ left: -4 }}
      />

      <div
        style={{
          width: ctrl.agentWidth,
          height: '100%',
          borderRadius: RADIUS.card,
          background: palette.raised,
          border: `1px solid ${palette.hairline}`,
          boxShadow: palette.panelLift,
          display: 'flex',
          flexDirection: 'column',
          overflow: 'hidden',
        }}
      >
        {/* Header (height 48px) — exact match to agent-panel.webp */}
        <div
          style={{
            height: AGENT_SIZING.headerHeight,
            paddingLeft: 16,
            paddingRight: 8,
            display: 'flex',
            alignItems: 'center',
            gap: 8,
            flexShrink: 0,
          }}
        >
          <SidGlyph size={19} color={palette.accent} />
          <span style={{ fontSize: 15, fontWeight: 700, letterSpacing: -0.2, color: palette.ink }}>Sid</span>

          {/* LivelyStatusPill */}
          {isNeedsOk && (
            <span
              style={{
                height: 22,
                padding: '0 9px 0 8px',
                borderRadius: 999,
                background: palette.isDark ? 'rgba(242,184,102,0.18)' : 'rgba(154,91,0,0.12)',
                display: 'inline-flex',
                alignItems: 'center',
                gap: 6,
                fontSize: 12,
                fontWeight: 600,
                whiteSpace: 'nowrap',
                flexShrink: 0,
                color: palette.ink,
              }}
            >
              <span style={{ width: 7, height: 7, borderRadius: '50%', background: palette.amber, flexShrink: 0 }} />
              <span>Needs your OK</span>
            </span>
          )}
          {isWorking && (
            <span
              style={{
                height: 22,
                padding: '0 9px 0 8px',
                borderRadius: 999,
                background: palette.tint(0.1),
                display: 'inline-flex',
                alignItems: 'center',
                gap: 6,
                fontSize: 12,
                fontWeight: 600,
                fontVariantNumeric: 'tabular-nums',
                whiteSpace: 'nowrap',
                flexShrink: 0,
                color: palette.ink,
              }}
            >
              <span style={{ width: 7, height: 7, borderRadius: '50%', background: palette.accent, flexShrink: 0 }} />
              <span>Working · {agentElapsedSec} s</span>
            </span>
          )}

          <div style={{ flex: 1 }} />

          <ChromeIconButton
            palette={palette}
            size={30}
            title="Chat history"
            onClick={() => ctrl.setAgentDemoScenario('done')}
          >
            <SfIcon name="clock.arrow.circlepath" size={14} />
          </ChromeIconButton>
          <ChromeIconButton
            palette={palette}
            size={30}
            disabled={agentMessages.length === 0 && !ctrl.agentDraft}
            title="Start a new chat"
            onClick={() => {
              ctrl.setAgentDemoScenario('empty');
              ctrl.setAgentDraft('');
            }}
          >
            <SfIcon name="square.and.pencil" size={14} />
          </ChromeIconButton>
          <ChromeIconButton palette={palette} size={30} title="More">
            <SfIcon name="ellipsis" size={14} />
          </ChromeIconButton>
          <ChromeIconButton
            palette={palette}
            size={30}
            title="Hide Sid (⌘K)"
            onClick={() => ctrl.setShowAgent(false)}
          >
            <SfIcon name="xmark" size={13} />
          </ChromeIconButton>
        </div>

        {/* Conversation Body */}
        <div className="thin-scrollbar" style={{ flex: 1, minHeight: 0, overflowY: 'auto', padding: '6px 16px 16px' }}>
          {agentMessages.length === 0 ? (
            /* Empty state — exact match to agent-panel.webp! */
            <div
              style={{
                minHeight: '100%',
                display: 'flex',
                flexDirection: 'column',
                alignItems: 'center',
                justifyContent: 'center',
                gap: 22,
                padding: '24px 0 12px',
              }}
            >
              <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', gap: 10, textAlign: 'center' }}>
                <div
                  style={{
                    width: 52,
                    height: 52,
                    borderRadius: 16,
                    background: palette.tint(0.1),
                    display: 'grid',
                    placeItems: 'center',
                  }}
                >
                  <SidGlyph size={26} color={palette.accent} />
                </div>
                <div style={{ fontSize: 18, fontWeight: 700, letterSpacing: -0.2, color: palette.ink }}>
                  What should I do on this page?
                </div>
                <div style={{ fontSize: 13.5, lineHeight: 1.45, color: palette.inkSecondary, maxWidth: 280 }}>
                  I work in this tab, show each step here, and you can stop me at any time.
                </div>
              </div>

              <div style={{ width: '100%', display: 'flex', flexDirection: 'column', gap: 8 }}>
                {EMPTY_SUGGESTIONS.map((s) => (
                  <AgentSuggestionCard
                    key={s.text}
                    palette={palette}
                    icon={s.icon}
                    text={s.text}
                    onClick={() => ctrl.setAgentDraft(s.text)}
                  />
                ))}
              </div>

              <div style={{ fontSize: 12, color: palette.inkTertiary, textAlign: 'center' }}>
                Tip: paste a task file with url: and done_when: lines.
              </div>
            </div>
          ) : (
            <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
              {agentMessages.map((msg) => {
                if (msg.role === 'person') {
                  return (
                    <div key={msg.id} style={{ display: 'flex', justifyContent: 'flex-end', paddingLeft: 40 }}>
                      <div
                        style={{
                          padding: '10px 14px',
                          borderRadius: '18px 18px 6px 18px',
                          background: palette.wash,
                          color: palette.ink,
                          fontSize: 14,
                          lineHeight: 1.45,
                        }}
                      >
                        {msg.text}
                      </div>
                    </div>
                  );
                }

                if (msg.role === 'agent_steps' && msg.steps) {
                  return (
                    <div
                      key={msg.id}
                      style={{
                        padding: '12px 14px 14px',
                        borderRadius: RADIUS.card,
                        background: palette.raised,
                        border: `1px solid ${palette.cardLine}`,
                        boxShadow: palette.tabLift,
                        display: 'flex',
                        flexDirection: 'column',
                        gap: 10,
                      }}
                    >
                      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                        <span style={{ fontSize: 12, fontWeight: 600, color: palette.inkSecondary }}>{msg.text}</span>
                        <span style={{ fontSize: 12, color: palette.inkSecondary }}>Step {msg.steps.length}</span>
                      </div>
                      <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                        {msg.steps.map((st, idx) => (
                          <div key={idx} style={{ display: 'flex', alignItems: 'flex-start', gap: 10 }}>
                            <span
                              style={{
                                width: 18,
                                height: 18,
                                borderRadius: '50%',
                                background: st.done ? palette.wash : 'transparent',
                                border: st.done ? 'none' : `2px solid ${palette.tint(0.25)}`,
                                borderTopColor: st.done ? undefined : palette.accent,
                                animation: st.done ? undefined : 'sidSpin 0.9s linear infinite',
                                display: 'grid',
                                placeItems: 'center',
                                flexShrink: 0,
                                marginTop: 1,
                              }}
                            >
                              {st.done && <SfIcon name="checkmark" size={9} color={palette.inkSecondary} strokeWidth={2.8} />}
                            </span>
                            <div style={{ fontSize: 13, fontWeight: st.done ? 400 : 600, color: palette.ink, lineHeight: 1.4 }}>
                              {st.text}
                              {st.detail && (
                                <div style={{ fontSize: 12, fontWeight: 400, color: palette.inkSecondary }}>{st.detail}</div>
                              )}
                            </div>
                          </div>
                        ))}
                      </div>
                    </div>
                  );
                }

                if (msg.role === 'agent_permission') {
                  if (msg.permissionState && msg.permissionState !== 'open') {
                    return (
                      <div key={msg.id} style={{ display: 'flex', alignItems: 'center', gap: 6, fontSize: 12.5 }}>
                        <SfIcon
                          name="checkmark.circle.fill"
                          size={14}
                          color={msg.permissionState === 'allowed' ? palette.mint : palette.inkTertiary}
                        />
                        <span style={{ fontWeight: 600 }}>
                          {msg.permissionState === 'allowed' ? 'Allowed' : 'Not allowed'}
                        </span>
                        <span style={{ color: palette.inkSecondary }}>· Press “{msg.permissionButton}”</span>
                      </div>
                    );
                  }
                  return (
                    <div
                      key={msg.id}
                      style={{
                        padding: 14,
                        borderRadius: RADIUS.card,
                        background: palette.raised,
                        border: `1px solid ${palette.cardLine}`,
                        boxShadow: palette.decisionLift,
                        display: 'flex',
                        flexDirection: 'column',
                        gap: 12,
                      }}
                    >
                      <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
                        <span
                          style={{
                            width: 28,
                            height: 28,
                            borderRadius: '50%',
                            background: palette.isDark ? 'rgba(242,184,102,0.2)' : 'rgba(154,91,0,0.12)',
                            display: 'grid',
                            placeItems: 'center',
                          }}
                        >
                          <SfIcon name="exclamationmark.shield" size={14} color={palette.amber} />
                        </span>
                        <span style={{ fontSize: 14, fontWeight: 700, flex: 1 }}>Allow this step?</span>
                        <span
                          style={{
                            height: 22,
                            padding: '0 9px',
                            borderRadius: 999,
                            background: palette.wash,
                            fontSize: 12,
                            fontWeight: 600,
                            display: 'inline-flex',
                            alignItems: 'center',
                            gap: 5,
                          }}
                        >
                          <SfIcon name="pause.fill" size={8} />
                          <span>Paused</span>
                        </span>
                      </div>
                      <div
                        style={{
                          padding: '10px 12px',
                          borderRadius: 12,
                          background: palette.wash,
                          display: 'flex',
                          alignItems: 'center',
                          gap: 8,
                          fontSize: 13.5,
                        }}
                      >
                        <SfIcon name="cursorarrow" size={13} />
                        <span>Press</span>
                        <span
                          style={{
                            padding: '3px 10px',
                            borderRadius: 8,
                            background: palette.raised,
                            border: `1px solid ${palette.outline}`,
                            fontSize: 13,
                            fontWeight: 600,
                          }}
                        >
                          {msg.permissionButton}
                        </span>
                      </div>
                      <div style={{ fontSize: 13.5, color: palette.ink }}>{msg.text}</div>
                      <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 8 }}>
                        <button
                          type="button"
                          onClick={() => ctrl.answerAgentPermission(true)}
                          style={{
                            height: 40,
                            borderRadius: 999,
                            background: palette.accentFill,
                            color: palette.onAccentFill,
                            boxShadow: palette.buttonLiftAccent,
                            fontSize: 14,
                            fontWeight: 600,
                          }}
                        >
                          Allow
                        </button>
                        <button
                          type="button"
                          onClick={() => ctrl.answerAgentPermission(false)}
                          style={{
                            height: 40,
                            borderRadius: 999,
                            background: palette.raised,
                            border: `1px solid ${palette.controlLine}`,
                            color: palette.ink,
                            fontSize: 14,
                            fontWeight: 600,
                          }}
                        >
                          Don&apos;t allow
                        </button>
                      </div>
                    </div>
                  );
                }

                // agent_done
                return (
                  <div key={msg.id} style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
                    <div style={{ display: 'flex', alignItems: 'center', gap: 6, fontSize: 12.5 }}>
                      <SfIcon name="checkmark.circle.fill" size={14} color={palette.mint} />
                      <span style={{ fontWeight: 600 }}>Done</span>
                      {msg.statusLine && <span style={{ color: palette.inkSecondary }}>· {msg.statusLine}</span>}
                    </div>
                    <div style={{ fontSize: 14, lineHeight: 1.5, color: palette.ink, whiteSpace: 'pre-line' }}>
                      {msg.text}
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>

        {/* Composer (18px corners, addressLift, halo on focus) */}
        <div style={{ padding: '0 12px 12px 12px', position: 'relative' }}>
          <div
            onMouseEnter={() => setComposerHover(true)}
            onMouseLeave={() => setComposerHover(false)}
            style={{
              padding: '10px 10px 10px 12px',
              borderRadius: RADIUS.composer,
              background: palette.composerFill,
              border: `${composerFocused ? 1.5 : 1}px solid ${composerFocused ? palette.accent : palette.composerLine}`,
              boxShadow: composerFocused
                ? `0 0 0 3px ${palette.tint(0.18)}, ${palette.addressLiftHover}`
                : composerHover
                  ? palette.addressLiftHover
                  : palette.addressLiftRest,
              display: 'flex',
              flexDirection: 'column',
              gap: 8,
              transition: `box-shadow ${MOTION.hover}, border-color ${MOTION.hover}`,
            }}
          >
            {/* Tab context chip (when on a web page) */}
            {host && (
              <div
                style={{
                  alignSelf: 'flex-start',
                  height: 24,
                  padding: '0 9px 0 6px',
                  borderRadius: 999,
                  background: isWorking ? palette.tint(0.1) : palette.wash,
                  display: 'inline-flex',
                  alignItems: 'center',
                  gap: 6,
                  fontSize: 12,
                  fontWeight: 500,
                  color: palette.ink,
                }}
              >
                <span
                  style={{
                    width: 14,
                    height: 14,
                    borderRadius: '50%',
                    background: palette.ink,
                    color: palette.raised,
                    fontSize: 8.5,
                    fontWeight: 800,
                    display: 'grid',
                    placeItems: 'center',
                  }}
                >
                  {host.charAt(0).toUpperCase()}
                </span>
                <span>{isWorking ? `Working in ${host}` : host}</span>
              </div>
            )}

            <textarea
              rows={1}
              value={ctrl.agentDraft}
              onChange={(e) => ctrl.setAgentDraft(e.target.value)}
              onFocus={() => setComposerFocused(true)}
              onBlur={() => setComposerFocused(false)}
              onKeyDown={(e) => {
                if (e.key === 'Enter' && !e.shiftKey) {
                  e.preventDefault();
                  ctrl.submitAgentPrompt(ctrl.agentDraft);
                }
              }}
              placeholder={running ? 'Tell Sid something while it works' : 'Ask Sid to do something on this page'}
              style={{
                width: '100%',
                resize: 'none',
                border: 'none',
                outline: 'none',
                background: 'transparent',
                color: palette.ink,
                fontSize: 14,
                lineHeight: 1.4,
                fontFamily: 'inherit',
                padding: '0 2px',
              }}
            />

            {/* Controls row */}
            <div style={{ display: 'flex', alignItems: 'center', gap: 4, position: 'relative' }}>
              {/* Options button */}
              <div style={{ position: 'relative' }}>
                <ChromeIconButton
                  palette={palette}
                  size={28}
                  active={openMenu === 'options'}
                  title="How I see the page"
                  onClick={() => setOpenMenu((m) => (m === 'options' ? 'none' : 'options'))}
                >
                  <SfIcon name="slider.horizontal.3" size={13} />
                </ChromeIconButton>
                {openMenu === 'options' && (
                  <PopoverShell palette={palette} width={260} align="left" side="top" caretOffset={12} onClose={() => setOpenMenu('none')}>
                    <div style={{ padding: 6, display: 'flex', flexDirection: 'column', gap: 2 }}>
                      <div style={{ fontSize: 11.5, fontWeight: 600, color: palette.inkSecondary, padding: '4px 8px' }}>
                        How I see the page
                      </div>
                      {(
                        [
                          { id: 'image', title: 'Screen', desc: 'A screenshot at every step.' },
                          { id: 'dom', title: 'Page', desc: 'Controls and text, no picture.' },
                          { id: 'hybrid', title: 'Both', desc: 'Controls and a picture together.' },
                        ] as const
                      ).map((opt) => (
                        <button
                          key={opt.id}
                          type="button"
                          onClick={() => {
                            ctrl.setAgentViewMode(opt.id);
                            setOpenMenu('none');
                          }}
                          style={{
                            padding: '6px 8px',
                            borderRadius: 10,
                            background: ctrl.agentViewMode === opt.id ? palette.tint(0.08) : 'transparent',
                            display: 'flex',
                            gap: 8,
                            textAlign: 'left',
                          }}
                        >
                          <LivelyRadioMark picked={ctrl.agentViewMode === opt.id} palette={palette} />
                          <div>
                            <div style={{ fontSize: 13, fontWeight: 600 }}>{opt.title}</div>
                            <div style={{ fontSize: 11.5, color: palette.inkSecondary }}>{opt.desc}</div>
                          </div>
                        </button>
                      ))}
                    </div>
                  </PopoverShell>
                )}
              </div>

              {/* Model chip */}
              <div style={{ position: 'relative', minWidth: 0 }}>
                <button
                  type="button"
                  disabled={running}
                  onClick={() => setOpenMenu((m) => (m === 'model' ? 'none' : 'model'))}
                  style={{
                    height: 28,
                    padding: '0 8px 0 7px',
                    borderRadius: 999,
                    background: palette.wash,
                    color: running ? palette.inkTertiary : palette.ink,
                    display: 'inline-flex',
                    alignItems: 'center',
                    gap: 5,
                    fontSize: 12,
                    fontWeight: 500,
                    whiteSpace: 'nowrap',
                  }}
                >
                  <SfIcon name="cpu" size={11} />
                  <span style={{ maxWidth: 100, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                    {shortModel}
                  </span>
                  {!running && <SfIcon name="chevron.down" size={8} color={palette.inkSecondary} strokeWidth={2.5} />}
                </button>
                {openMenu === 'model' && (
                  <PopoverShell palette={palette} width={230} align="left" side="top" caretOffset={36} onClose={() => setOpenMenu('none')}>
                    <div style={{ padding: 6, display: 'flex', flexDirection: 'column', gap: 2 }}>
                      {['anthropic/claude-sonnet-5.5', 'openai/gpt-5.4', 'google/gemini-3-pro'].map((m) => (
                        <button
                          key={m}
                          type="button"
                          onClick={() => {
                            ctrl.setAgentModel(m);
                            setOpenMenu('none');
                          }}
                          style={{
                            height: 30,
                            padding: '0 8px',
                            borderRadius: 8,
                            background: ctrl.agentModel === m ? palette.tint(0.1) : 'transparent',
                            color: palette.ink,
                            fontSize: 12.5,
                            textAlign: 'left',
                          }}
                        >
                          {m.split('/').pop()}
                        </button>
                      ))}
                    </div>
                  </PopoverShell>
                )}
              </div>

              <div style={{ flex: 1 }} />

              {/* Autonomy pill (Ask first / Auto) */}
              <div style={{ position: 'relative', flexShrink: 0 }}>
                <button
                  type="button"
                  disabled={running}
                  onClick={() => setOpenMenu((m) => (m === 'autonomy' ? 'none' : 'autonomy'))}
                  style={{
                    height: 28,
                    padding: '0 9px 0 8px',
                    borderRadius: 999,
                    background: palette.composerFill,
                    border: `1px solid ${running ? palette.cardLine : palette.composerLine}`,
                    color: running ? palette.inkTertiary : palette.ink,
                    display: 'inline-flex',
                    alignItems: 'center',
                    gap: 5,
                    fontSize: 12,
                    fontWeight: 500,
                    whiteSpace: 'nowrap',
                    flexShrink: 0,
                  }}
                >
                  <SfIcon
                    name={ctrl.agentAutonomy === 'ask' ? 'checkmark.shield.fill' : 'bolt.fill'}
                    size={11}
                    color={running ? palette.inkTertiary : ctrl.agentAutonomy === 'ask' ? palette.mint : palette.amber}
                  />
                  <span>{ctrl.agentAutonomy === 'ask' ? 'Ask first' : 'Auto'}</span>
                  {!running && <SfIcon name="chevron.down" size={8} color={palette.inkSecondary} strokeWidth={2.5} />}
                </button>
                {openMenu === 'autonomy' && (
                  <PopoverShell palette={palette} width={250} align="right" side="top" caretOffset={20} onClose={() => setOpenMenu('none')}>
                    <div style={{ padding: 6, display: 'flex', flexDirection: 'column', gap: 2 }}>
                      <div style={{ fontSize: 11.5, fontWeight: 600, color: palette.inkSecondary, padding: '4px 8px' }}>
                        When I ask you first
                      </div>
                      {(
                        [
                          { id: 'ask', title: 'Ask first', desc: 'Checks before submitting, paying or signing up.' },
                          { id: 'auto', title: 'Auto', desc: 'Makes every decision automatically.' },
                        ] as const
                      ).map((opt) => (
                        <button
                          key={opt.id}
                          type="button"
                          onClick={() => {
                            ctrl.setAgentAutonomy(opt.id);
                            setOpenMenu('none');
                          }}
                          style={{
                            padding: '6px 8px',
                            borderRadius: 10,
                            background: ctrl.agentAutonomy === opt.id ? palette.tint(0.08) : 'transparent',
                            display: 'flex',
                            gap: 8,
                            textAlign: 'left',
                          }}
                        >
                          <LivelyRadioMark picked={ctrl.agentAutonomy === opt.id} palette={palette} />
                          <div>
                            <div style={{ fontSize: 13, fontWeight: 600 }}>{opt.title}</div>
                            <div style={{ fontSize: 11.5, color: palette.inkSecondary }}>{opt.desc}</div>
                          </div>
                        </button>
                      ))}
                    </div>
                  </PopoverShell>
                )}
              </div>

              {/* Stop button (ink circle with raised square, while running) */}
              {running && (
                <button
                  type="button"
                  title="Stop Sid"
                  onClick={() => ctrl.stopAgentRun()}
                  style={{
                    width: 32,
                    height: 32,
                    borderRadius: '50%',
                    background: palette.ink,
                    boxShadow: palette.buttonLiftInk,
                    display: 'grid',
                    placeItems: 'center',
                  }}
                >
                  <span style={{ width: 10, height: 10, borderRadius: 2.5, background: palette.raised }} />
                </button>
              )}

              {/* Send button (Sid blue on shadow when ready, hover grey when empty) */}
              <button
                type="button"
                disabled={!canSend}
                title="Send"
                onClick={() => ctrl.submitAgentPrompt(ctrl.agentDraft)}
                style={{
                  width: 32,
                  height: 32,
                  borderRadius: '50%',
                  background: canSend ? palette.accentFill : palette.hover,
                  color: canSend ? palette.onAccentFill : palette.inkTertiary,
                  boxShadow: canSend ? palette.buttonLiftAccent : 'none',
                  display: 'grid',
                  placeItems: 'center',
                }}
              >
                <SfIcon name="arrow.up" size={13} strokeWidth={2.4} />
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}

function AgentSuggestionCard({
  palette,
  icon,
  text,
  onClick,
}: {
  palette: Palette;
  icon: SfIconName;
  text: string;
  onClick: () => void;
}) {
  const [hover, setHover] = useState(false);
  return (
    <button
      type="button"
      onClick={onClick}
      onMouseEnter={() => setHover(true)}
      onMouseLeave={() => setHover(false)}
      style={{
        width: '100%',
        padding: '11px 12px',
        borderRadius: RADIUS.card,
        background: palette.raised,
        border: `1px solid ${hover ? palette.outline : palette.cardLine}`,
        boxShadow: hover ? palette.decisionLift : palette.tabLift,
        display: 'flex',
        alignItems: 'center',
        gap: 12,
        textAlign: 'left',
        transition: `box-shadow ${MOTION.hover}, border-color ${MOTION.hover}`,
      }}
    >
      <span
        style={{
          width: 28,
          height: 28,
          borderRadius: '50%',
          background: palette.tint(0.1),
          color: palette.accent,
          display: 'grid',
          placeItems: 'center',
          flexShrink: 0,
        }}
      >
        <SfIcon name={icon} size={12} color={palette.accent} />
      </span>
      <span style={{ fontSize: 13, fontWeight: 500, lineHeight: 1.38, color: palette.ink }}>{text}</span>
    </button>
  );
}
