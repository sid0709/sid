import { useState } from 'react';
import { PROFILE_COLORS } from '../theme/palette';
import { MOTION } from '../theme/tokens';
import type { BrowserController } from '../state/useBrowserState';
import { MoonMark, SfIcon, SidLogoTile } from './Icons';
import { TrafficLights } from './WindowControls';

// Exact reproduction of ProfilesWindow.swift ("Who's using Sid?") — matching Screenshot 4!
export function ProfilesWindowModal({ ctrl }: { ctrl: BrowserController }) {
  const { palette, profiles } = ctrl;
  const dark = palette.isDark;
  const ground = dark ? '#030307' : '#F4F6FB';
  const wash = (strength: number) =>
    dark ? `rgba(255,255,255,${strength})` : `rgba(0,0,0,${strength * 0.7})`;

  return (
    <div
      onMouseDown={() => ctrl.setShowProfilesWindow(false)}
      style={{
        position: 'fixed',
        inset: 0,
        zIndex: 140,
        background: dark ? 'rgba(0,0,0,0.62)' : 'rgba(15,20,35,0.34)',
        display: 'grid',
        placeItems: 'center',
        padding: 24,
      }}
    >
      <div
        className="sid-popover-enter"
        onMouseDown={(e) => e.stopPropagation()}
        style={{
          width: 'min(920px, 94vw)',
          height: 'min(680px, 88vh)',
          borderRadius: 16,
          overflow: 'hidden',
          background: ground,
          border: `1px solid ${dark ? 'rgba(255,255,255,0.12)' : 'rgba(0,0,0,0.10)'}`,
          boxShadow: '0 28px 90px rgba(0,0,0,0.55)',
          display: 'flex',
          flexDirection: 'column',
          color: palette.ink,
        }}
      >
        {/* Top bar (height 40px) */}
        <div
          style={{
            height: 40,
            background: dark ? 'rgba(0,0,0,0.38)' : 'rgba(255,255,255,0.6)',
            borderBottom: `1px solid ${palette.hairline}`,
            display: 'flex',
            alignItems: 'center',
            flexShrink: 0,
          }}
        >
          <TrafficLights
            headerHeight={40}
            palette={palette}
            onToggleFullScreen={() => ctrl.setShowProfilesWindow(false)}
          />
          <span
            style={{
              fontSize: 13,
              fontWeight: 600,
              color: palette.inkSecondary,
              paddingLeft: 16,
            }}
          >
            Sid Browser
          </span>
          <div style={{ flex: 1 }} />
          <button
            type="button"
            onClick={() => ctrl.setShowProfilesWindow(false)}
            style={{
              marginRight: 12,
              fontSize: 12,
              color: palette.inkSecondary,
              padding: '4px 10px',
              borderRadius: 8,
            }}
          >
            Close
          </button>
        </div>

        {/* Hero */}
        <div
          style={{
            display: 'flex',
            flexDirection: 'column',
            alignItems: 'center',
            textAlign: 'center',
            padding: '24px 24px 16px',
            gap: 12,
            flexShrink: 0,
          }}
        >
          <div style={{ paddingBottom: 8 }}>
            <SidLogoTile size={92} dark={dark} />
          </div>
          <div style={{ fontSize: 34, fontWeight: 400, letterSpacing: -0.4, color: palette.ink }}>
            Who&rsquo;s using Sid?
          </div>
          <div
            style={{
              fontSize: 14.5,
              color: palette.inkSecondary,
              maxWidth: 580,
              lineHeight: 1.45,
            }}
          >
            Each profile keeps its own sign-ins, history, bookmarks and memory vault, so you can be two people on one site. The theme and settings are shared by every profile.
          </div>
        </div>

        {/* Profile Cards Grid */}
        <div className="thin-scrollbar" style={{ flex: 1, overflowY: 'auto', padding: '4px 32px 24px' }}>
          <div
            style={{
              maxWidth: 4 * 216 + 3 * 16,
              margin: '0 auto',
              display: 'grid',
              gridTemplateColumns: 'repeat(auto-fill, minmax(176px, 1fr))',
              gap: 16,
            }}
          >
            {profiles.map((p) => {
              const tone = PROFILE_COLORS[p.colorIndex % PROFILE_COLORS.length].hex;
              return (
                <ProfileCardItem
                  key={p.id}
                  name={p.name}
                  caption={p.isDefault ? 'The agent works here' : 'From Chrome'}
                  tone={tone}
                  phase={p.moonPhase}
                  wash={wash}
                  accent={palette.accent}
                  ink={palette.ink}
                  inkSecondary={palette.inkSecondary}
                  onOpen={() => ctrl.switchProfile(p.id)}
                  onRename={(n) => ctrl.renameProfile(p.id, n)}
                />
              );
            })}

            {/* Add Profile Card */}
            <AddProfileCardItem
              wash={wash}
              accent={palette.accent}
              ink={palette.ink}
              onClick={() => ctrl.addProfile()}
            />
          </div>
        </div>

        {/* Footer */}
        <div
          style={{
            borderTop: `1px solid ${palette.hairline}`,
            background: dark ? 'rgba(0,0,0,0.30)' : 'rgba(255,255,255,0.65)',
            padding: '16px 24px',
            display: 'flex',
            alignItems: 'center',
            gap: 12,
            flexShrink: 0,
          }}
        >
          <button
            type="button"
            onClick={() => ctrl.openGuestMode()}
            style={{
              height: 36,
              padding: '0 14px',
              borderRadius: 999,
              border: `1.2px solid ${palette.tint(0.55)}`,
              background: palette.tint(0.08),
              color: palette.accent,
              fontSize: 13.5,
              fontWeight: 500,
              display: 'inline-flex',
              alignItems: 'center',
              gap: 8,
            }}
          >
            <SfIcon name="person.crop.square" size={15} color={palette.accent} />
            <span>Guest mode</span>
          </button>

          <button
            type="button"
            onClick={() => ctrl.setShowProfilesWindow(false)}
            style={{
              height: 36,
              padding: '0 12px',
              borderRadius: 999,
              color: palette.inkSecondary,
              fontSize: 13.5,
              fontWeight: 500,
              display: 'inline-flex',
              alignItems: 'center',
              gap: 8,
            }}
          >
            <SfIcon name="square.and.arrow.down" size={15} color={palette.inkSecondary} />
            <span>Import from Chrome or Safari…</span>
          </button>

          <div style={{ flex: 1 }} />

          <label
            style={{
              display: 'inline-flex',
              alignItems: 'center',
              gap: 8,
              cursor: 'pointer',
              fontSize: 13.5,
              color: palette.ink,
            }}
          >
            <button
              type="button"
              role="checkbox"
              aria-checked={ctrl.showProfilesOnStartup}
              onClick={() => ctrl.setShowProfilesOnStartup((v) => !v)}
              style={{
                width: 18,
                height: 18,
                borderRadius: 5,
                background: ctrl.showProfilesOnStartup ? palette.accentFill : 'transparent',
                border: ctrl.showProfilesOnStartup ? 'none' : `1.5px solid ${palette.controlLine}`,
                display: 'grid',
                placeItems: 'center',
              }}
            >
              {ctrl.showProfilesOnStartup && <SfIcon name="checkmark" size={11} color="#FFFFFF" strokeWidth={2.8} />}
            </button>
            <span>Show on startup</span>
          </label>
        </div>
      </div>
    </div>
  );
}

function ProfileCardItem({
  name,
  caption,
  tone,
  phase,
  wash,
  accent,
  ink,
  inkSecondary,
  onOpen,
  onRename,
}: {
  name: string;
  caption: string;
  tone: string;
  phase: BrowserController['activeProfile']['moonPhase'];
  wash: (s: number) => string;
  accent: string;
  ink: string;
  inkSecondary: string;
  onOpen: () => void;
  onRename: (next: string) => void;
}) {
  const [hover, setHover] = useState(false);
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState(name);

  return (
    <div
      onMouseEnter={() => setHover(true)}
      onMouseLeave={() => setHover(false)}
      onClick={() => {
        if (!editing) onOpen();
      }}
      style={{
        position: 'relative',
        height: 184,
        borderRadius: 18,
        background: wash(hover ? 0.09 : 0.055),
        border: `1px solid ${wash(hover ? 0.24 : 0.13)}`,
        padding: '16px 12px',
        display: 'flex',
        flexDirection: 'column',
        alignItems: 'center',
        justifyContent: 'space-between',
        cursor: 'pointer',
        transition: `background ${MOTION.hover}, border-color ${MOTION.hover}`,
      }}
    >
      {/* Inline editable name */}
      <div
        onClick={(e) => {
          e.stopPropagation();
          setDraft(name);
          setEditing(true);
        }}
        style={{
          maxWidth: '100%',
          padding: editing ? '0 4px' : '0 28px',
          display: 'flex',
          flexDirection: 'column',
          alignItems: 'center',
          gap: 3,
        }}
      >
        {editing ? (
          <input
            autoFocus
            value={draft}
            onChange={(e) => setDraft(e.target.value)}
            onBlur={() => {
              onRename(draft);
              setEditing(false);
            }}
            onKeyDown={(e) => {
              if (e.key === 'Enter') {
                onRename(draft);
                setEditing(false);
              }
              if (e.key === 'Escape') setEditing(false);
            }}
            style={{
              width: '100%',
              textAlign: 'center',
              background: 'transparent',
              border: 'none',
              outline: 'none',
              fontSize: 14,
              fontWeight: 500,
              color: ink,
            }}
          />
        ) : (
          <span
            style={{
              fontSize: 14,
              fontWeight: 500,
              color: ink,
              overflow: 'hidden',
              textOverflow: 'ellipsis',
              whiteSpace: 'nowrap',
              maxWidth: '100%',
            }}
          >
            {name}
          </span>
        )}
        <span
          style={{
            width: '100%',
            height: 2,
            borderRadius: 999,
            background: editing ? accent : hover ? wash(0.25) : 'transparent',
          }}
        />
      </div>

      {/* ⋮ corner button */}
      {!editing && (
        <button
          type="button"
          onClick={(e) => {
            e.stopPropagation();
            setDraft(name);
            setEditing(true);
          }}
          title="Rename profile"
          style={{
            position: 'absolute',
            top: 8,
            right: 8,
            width: 30,
            height: 30,
            borderRadius: '50%',
            display: 'grid',
            placeItems: 'center',
            color: inkSecondary,
          }}
        >
          <SfIcon name="ellipsis.vertical" size={16} />
        </button>
      )}

      {/* 76px MoonMark with 4px padded hover ring */}
      <div
        style={{
          padding: 4,
          borderRadius: '50%',
          border: `${hover ? 2 : 1}px solid ${hover ? accent : wash(0.14)}`,
          transition: `border-color ${MOTION.hover}`,
        }}
      >
        <MoonMark phase={phase} tone={tone} size={76} />
      </div>

      <div style={{ fontSize: 12, color: inkSecondary, height: 16 }}>{caption}</div>
    </div>
  );
}

function AddProfileCardItem({
  wash,
  accent,
  ink,
  onClick,
}: {
  wash: (s: number) => string;
  accent: string;
  ink: string;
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
        height: 184,
        borderRadius: 18,
        border: `1.5px dashed ${wash(hover ? 0.3 : 0.16)}`,
        background: hover ? wash(0.05) : 'transparent',
        display: 'flex',
        flexDirection: 'column',
        alignItems: 'center',
        justifyContent: 'center',
        gap: 14,
        transition: `background ${MOTION.hover}, border-color ${MOTION.hover}`,
      }}
    >
      <span
        style={{
          width: 68,
          height: 68,
          borderRadius: '50%',
          background: 'rgba(61,108,245,0.14)',
          color: accent,
          display: 'grid',
          placeItems: 'center',
        }}
      >
        <SfIcon name="plus" size={24} color={accent} strokeWidth={2} />
      </span>
      <span style={{ fontSize: 14, fontWeight: 600, color: ink }}>Add</span>
    </button>
  );
}
