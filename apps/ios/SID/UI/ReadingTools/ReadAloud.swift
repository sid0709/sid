import AVFoundation
import NaturalLanguage

/// Reads the paragraphs of a page aloud with the system's voices. The voice is the one of the language the text is in (found
/// by `NLLanguageRecognizer`), the sound ducks other audio and goes on with the screen locked. It tells the owner which
/// paragraph it has come to (`onPart`), so that the page can show where it is.
@MainActor
final class ReadAloud: NSObject, ObservableObject, AVSpeechSynthesizerDelegate {
    enum State { case idle, playing, paused }

    /// The speeds the person can choose, as multiples of the normal pace.
    static let speeds: [Double] = [0.75, 1, 1.25, 1.5, 2]

    @Published private(set) var state = State.idle
    /// The paragraph being read, and how many there are.
    @Published private(set) var index = 0
    @Published private(set) var count = 0
    @Published private(set) var speed = 1.0

    /// Called when a new paragraph begins, and when reading ends (done or stopped).
    var onPart: ((Int) -> Void)?
    var onStopped: (() -> Void)?

    private let synthesizer = AVSpeechSynthesizer()
    private var parts: [String] = []
    private var voice: AVSpeechSynthesisVoice?
    /// The utterances now queued, with the paragraph each belongs to.
    private var queued: [(utterance: AVSpeechUtterance, part: Int)] = []
    /// The paragraph last reported to `onPart`.
    private var reported = -1

    override init() {
        super.init()
        synthesizer.delegate = self
    }

    // MARK: Controls

    /// Starts reading `parts` from the paragraph `first`.
    func start(parts: [String], from first: Int = 0) {
        self.parts = parts
        count = parts.count
        voice = Self.voice(for: parts)
        let session = AVAudioSession.sharedInstance()
        try? session.setCategory(.playback, mode: .spokenAudio, options: [.duckOthers])
        try? session.setActive(true)
        play(from: first)
    }

    func togglePause() {
        switch state {
        case .playing:
            if synthesizer.pauseSpeaking(at: .word) { state = .paused }
        case .paused:
            if synthesizer.continueSpeaking() { state = .playing }
        case .idle:
            break
        }
    }

    /// Goes to the paragraph `delta` away (negative: back).
    func skip(_ delta: Int) {
        guard state != .idle else { return }
        play(from: min(max(index + delta, 0), max(count - 1, 0)))
    }

    func setSpeed(_ value: Double) {
        guard speed != value else { return }
        speed = value
        // The paragraph in the making starts again at the new pace.
        if state != .idle { play(from: index) }
    }

    func stop() {
        guard state != .idle else { return }
        synthesizer.stopSpeaking(at: .immediate)
        finish()
    }

    // MARK: Speaking

    private func play(from first: Int) {
        queued.removeAll()
        reported = -1
        synthesizer.stopSpeaking(at: .immediate)
        guard first < parts.count else {
            finish()
            return
        }
        let rate = min(AVSpeechUtteranceMaximumSpeechRate, AVSpeechUtteranceDefaultSpeechRate * Float(speed))
        for part in first ..< parts.count {
            for piece in Self.pieces(of: parts[part]) {
                let utterance = AVSpeechUtterance(string: piece)
                utterance.voice = voice
                utterance.rate = rate
                utterance.preUtteranceDelay = 0
                utterance.postUtteranceDelay = 0.12
                queued.append((utterance, part))
            }
        }
        index = first
        state = .playing
        for entry in queued { synthesizer.speak(entry.utterance) }
    }

    private func finish() {
        queued.removeAll()
        state = .idle
        index = 0
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
        onStopped?()
    }

    // MARK: AVSpeechSynthesizerDelegate

    nonisolated func speechSynthesizer(_ synthesizer: AVSpeechSynthesizer, didStart utterance: AVSpeechUtterance) {
        Task { @MainActor in
            guard let entry = self.queued.first(where: { $0.utterance === utterance }), entry.part != self.reported else { return }
            self.reported = entry.part
            self.index = entry.part
            self.onPart?(entry.part)
        }
    }

    nonisolated func speechSynthesizer(_ synthesizer: AVSpeechSynthesizer, didFinish utterance: AVSpeechUtterance) {
        Task { @MainActor in
            // The last queued utterance ended: reading is over.
            if let last = self.queued.last, last.utterance === utterance { self.finish() }
        }
    }

    // MARK: Helpers

    /// A paragraph in pieces the voice takes well: at most about 1500 characters, cut at the end of a sentence.
    private static func pieces(of text: String) -> [String] {
        guard text.count > 1500 else { return [text] }
        var pieces: [String] = []
        var current = ""
        text.enumerateSubstrings(in: text.startIndex..., options: .bySentences) { sentence, _, _, _ in
            guard let sentence else { return }
            if current.count + sentence.count > 1500, !current.isEmpty {
                pieces.append(current)
                current = ""
            }
            current += sentence
        }
        if !current.isEmpty { pieces.append(current) }
        return pieces.isEmpty ? [text] : pieces
    }

    /// The voice for the language of the text: the exact one when the system has it, else the first of that language.
    private static func voice(for parts: [String]) -> AVSpeechSynthesisVoice? {
        let recognizer = NLLanguageRecognizer()
        recognizer.processString(String(parts.joined(separator: " ").prefix(800)))
        guard let code = recognizer.dominantLanguage?.rawValue else { return nil }
        if let exact = AVSpeechSynthesisVoice(language: code) { return exact }
        let base = String(code.prefix(2))
        let matching = AVSpeechSynthesisVoice.speechVoices().filter { $0.language.hasPrefix(base) }
        return matching.max { $0.quality.rawValue < $1.quality.rawValue }
    }
}
