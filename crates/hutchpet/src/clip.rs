//! The clips, their files and their frames in time.

/// Frames a second of every clip.
pub const FPS: u64 = 12;
/// Frames of every clip: 4 s at 12 fps.
pub const FRAMES: usize = 48;
/// How long one pass of a clip takes, in milliseconds.
pub const CLIP_MS: u64 = FRAMES as u64 * 1000 / FPS;

/// Who plays the sloth: each has its own performance of every clip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Character {
    #[default]
    Male,
    Female,
}

impl Character {
    pub fn key(self) -> &'static str {
        match self {
            Self::Male => "male",
            Self::Female => "female",
        }
    }

    /// The canvas every clip of the character is drawn on, in pixels: sloth-studio exports one per character, with
    /// the feet on one line, so clips swap without the sloth jumping.
    pub fn canvas(self) -> (u32, u32) {
        match self {
            Self::Male => (282, 256),
            Self::Female => (276, 256),
        }
    }
}

/// One clip of the library.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Clip {
    Idle,
    Looking,
    Thinking,
    Working,
    NeedsYou,
    Handoff,
    Taken,
    Stuck,
    Sleeping,
    Dancing,
    /// One-shot: a task arrives and the sloth gets up.
    Wake,
    /// One-shot: a task is done.
    Completed,
    /// One-shot: a task failed.
    Failed,
    /// One-shot: the person gives the tab back.
    Resume,
}

impl Clip {
    pub const ALL: [Self; 14] = [
        Self::Idle,
        Self::Looking,
        Self::Thinking,
        Self::Working,
        Self::NeedsYou,
        Self::Handoff,
        Self::Taken,
        Self::Stuck,
        Self::Sleeping,
        Self::Dancing,
        Self::Wake,
        Self::Completed,
        Self::Failed,
        Self::Resume,
    ];

    /// A loop plays round and round; a one-shot plays once.
    pub fn is_loop(self) -> bool {
        !matches!(
            self,
            Self::Wake | Self::Completed | Self::Failed | Self::Resume
        )
    }

    /// The clip's file: lossy animated WebP with alpha, [`FRAMES`] frames at [`FPS`].
    pub fn bytes(self, character: Character) -> &'static [u8] {
        macro_rules! files {
            ($($clip:ident => $name:literal),+ $(,)?) => {
                match (character, self) {
                    $(
                        (Character::Male, Self::$clip) => {
                            include_bytes!(concat!("../assets/male/", $name, ".webp")).as_slice()
                        }
                        (Character::Female, Self::$clip) => {
                            include_bytes!(concat!("../assets/female/", $name, ".webp")).as_slice()
                        }
                    )+
                }
            };
        }
        files!(
            Idle => "idle",
            Looking => "looking",
            Thinking => "thinking",
            Working => "working",
            NeedsYou => "needs_you",
            Handoff => "handoff",
            Taken => "taken",
            Stuck => "stuck",
            Sleeping => "sleeping",
            Dancing => "dancing",
            Wake => "wake",
            Completed => "completed",
            Failed => "failed",
            Resume => "resume",
        )
    }
}

/// The frame of `clip`, begun at `start_ms`, to show at `now_ms`. A loop's last frame is drawn as its first, so the
/// first and the last frame shown are the same picture, not two near ones; a one-shot stays on its last frame.
pub fn frame_at(clip: Clip, start_ms: u64, now_ms: u64) -> usize {
    let index = (now_ms.saturating_sub(start_ms) * FPS / 1000) as usize;
    if clip.is_loop() {
        match index % FRAMES {
            last if last == FRAMES - 1 => 0,
            index => index,
        }
    } else {
        index.min(FRAMES - 1)
    }
}
