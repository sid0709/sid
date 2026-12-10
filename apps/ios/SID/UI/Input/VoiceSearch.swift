import AVFoundation
import Speech
import SwiftUI

/// Listens to the microphone and turns what is said into the words of a search. The Speech framework does the work, on the
/// device whenever the language allows it. It stops by itself a moment after the person stops talking (or, when nothing was
/// said, after a few seconds) and hands the words to `onFinish`.
@MainActor
final class VoiceSearchModel: ObservableObject {
    enum Phase: Equatable { case asking, listening, denied, unavailable, needsDevice, failed }

    @Published private(set) var phase = Phase.asking
    /// What has been heard so far.
    @Published private(set) var text = ""
    /// How loud it is now, 0 to 1, for the bars.
    @Published private(set) var level: Float = 0

    /// Called once with the words, when listening ends on its own or the person presses Search.
    var onFinish: ((String) -> Void)?

    private let recognizer: SFSpeechRecognizer?
    /// What is said must be recognised on the device, never sent away (private tabs).
    private let onDeviceOnly: Bool
    private let engine = AVAudioEngine()
    private var request: SFSpeechAudioBufferRecognitionRequest?
    private var task: SFSpeechRecognitionTask?
    private var silence: Task<Void, Never>?
    private var tap: MicTap?
    private var finished = false

    init(onDeviceOnly: Bool = false, locale: Locale = .current) {
        self.onDeviceOnly = onDeviceOnly
        recognizer = SFSpeechRecognizer(locale: locale) ?? SFSpeechRecognizer()
    }

    func start() {
        guard phase == .asking || phase == .failed else { return }
        phase = .asking
        Task { await begin() }
    }

    /// Stops listening and hands over what was heard.
    func finish() {
        guard !finished else { return }
        finished = true
        let words = text
        stop()
        onFinish?(words)
    }

    /// Stops listening and drops what was heard.
    func cancel() {
        finished = true
        stop()
    }

    // MARK: Listening

    private func begin() async {
        guard let recognizer, recognizer.isAvailable else {
            phase = .unavailable
            return
        }
        guard !onDeviceOnly || recognizer.supportsOnDeviceRecognition else {
            phase = .needsDevice
            return
        }
        guard await Self.allowed() else {
            phase = .denied
            return
        }
        do {
            try listen(with: recognizer)
        } catch {
            stop()
            phase = .failed
        }
    }

    /// The person's word for speech recognition, then for the microphone (the system asks the first time).
    private static func allowed() async -> Bool {
        let speech = await withCheckedContinuation { (answer: CheckedContinuation<SFSpeechRecognizerAuthorizationStatus, Never>) in
            SFSpeechRecognizer.requestAuthorization { answer.resume(returning: $0) }
        }
        guard speech == .authorized else { return false }
        return await AVAudioApplication.requestRecordPermission()
    }

    private func listen(with recognizer: SFSpeechRecognizer) throws {
        let session = AVAudioSession.sharedInstance()
        try session.setCategory(.record, mode: .measurement, options: .duckOthers)
        try session.setActive(true, options: .notifyOthersOnDeactivation)

        let request = SFSpeechAudioBufferRecognitionRequest()
        request.shouldReportPartialResults = true
        request.taskHint = .search
        // What is said stays on the device when the language can be recognised there.
        if recognizer.supportsOnDeviceRecognition { request.requiresOnDeviceRecognition = true }
        self.request = request

        let input = engine.inputNode
        input.removeTap(onBus: 0)
        let tap = MicTap(request: request) { [weak self] level in
            Task { @MainActor in self?.level = level }
        }
        tap.install(on: input, format: input.outputFormat(forBus: 0))
        self.tap = tap
        engine.prepare()
        try engine.start()

        task = recognizer.recognitionTask(with: request) { @Sendable [weak self] result, error in
            let words = result?.bestTranscription.formattedString
            let isFinal = result?.isFinal ?? false
            let failed = error != nil
            Task { @MainActor in self?.heard(words, final: isFinal, failed: failed) }
        }
        phase = .listening
        // Nothing said at all: give up after a few seconds.
        wait(for: 7)
    }

    private func heard(_ words: String?, final: Bool, failed: Bool) {
        guard phase == .listening, !finished else { return }
        if let words, !words.isEmpty, words != text {
            text = words
            wait(for: 1.5)
        }
        if final || failed { finish() }
    }

    /// Ends the listening when nothing new has been heard for `seconds`.
    private func wait(for seconds: Double) {
        silence?.cancel()
        silence = Task { [weak self] in
            try? await Task.sleep(nanoseconds: UInt64(seconds * 1_000_000_000))
            guard !Task.isCancelled else { return }
            self?.finish()
        }
    }

    private func stop() {
        silence?.cancel()
        silence = nil
        if engine.isRunning { engine.stop() }
        engine.inputNode.removeTap(onBus: 0)
        request?.endAudio()
        task?.cancel()
        request = nil
        task = nil
        tap = nil
        level = 0
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
    }
}

/// The part that runs on the audio thread: it passes each buffer on to the recogniser and reports how loud it was. It is a
/// class of its own, outside the main actor, because the system calls its closure from the audio thread.
private final class MicTap: @unchecked Sendable {
    private let request: SFSpeechAudioBufferRecognitionRequest
    private let report: @Sendable (Float) -> Void

    init(request: SFSpeechAudioBufferRecognitionRequest, report: @escaping @Sendable (Float) -> Void) {
        self.request = request
        self.report = report
    }

    func install(on node: AVAudioInputNode, format: AVAudioFormat) {
        node.installTap(onBus: 0, bufferSize: 1024, format: format) { [self] buffer, _ in
            request.append(buffer)
            report(Self.level(of: buffer))
        }
    }

    /// The loudness of a buffer from 0 (silence) to 1: its root-mean-square on a scale of -50 to 0 decibels.
    private static func level(of buffer: AVAudioPCMBuffer) -> Float {
        guard let samples = buffer.floatChannelData?[0] else { return 0 }
        let count = Int(buffer.frameLength)
        guard count > 0 else { return 0 }
        var sum: Float = 0
        for index in 0 ..< count { sum += samples[index] * samples[index] }
        let rms = (sum / Float(count)).squareRoot()
        let decibels = 20 * log10(max(rms, 0.000_01))
        return max(0, min(1, (decibels + 50) / 50))
    }
}
