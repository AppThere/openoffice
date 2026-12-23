import RsoFfi

/// The title and status texts, as the other shells write them.
public enum StatusText {
    public static func title(_ s: Status) -> String { (s.modified ? "• " : "") + s.title }

    public static func page(_ s: Status) -> String { "Page \(s.page) of \(s.pages)" }

    public static func words(_ s: Status) -> String {
        "\(s.words) \(s.words == 1 ? "word" : "words"), \(s.characters) \(s.characters == 1 ? "character" : "characters")"
    }

    public static func zoom(_ s: Status) -> String { "\(s.zoomPercent)%" }
}
