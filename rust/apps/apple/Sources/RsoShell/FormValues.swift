import Foundation
import RsoFfi

/// Form values as a native form shows them: a colour as `#RRGGBB`, a choice by its index.
public enum FormValues {
    public static func colorText(_ v: FieldValue) -> String {
        switch v {
        case let .number(n): return String(format: "#%06X", Int(n) & 0xFFFFFF)
        case let .text(t): return t
        default: return ""
        }
    }

    /// A colour typed as `#RRGGBB` or `RRGGBB`; `.empty` when blank, nil when it isn't one.
    public static func parseColor(_ text: String) -> FieldValue? {
        var t = text.trimmingCharacters(in: .whitespaces)
        if t.hasPrefix("#") { t.removeFirst() }
        if t.isEmpty { return .empty }
        guard t.count == 6, let rgb = Int(t, radix: 16) else { return nil }
        return .number(value: Double(rgb))
    }

    public static func choiceIndex(_ options: [ChoiceOption], _ v: FieldValue) -> Int? {
        guard case let .number(n) = v else { return nil }
        return options.firstIndex { $0.value == Int64(n.rounded()) }
    }

    public static func choice(_ options: [ChoiceOption], _ index: Int?) -> FieldValue {
        guard let index, options.indices.contains(index) else { return .empty }
        return .number(value: Double(options[index].value))
    }

    /// A number as typed, or `.empty` when blank; nil when it isn't a number.
    public static func parseNumber(_ text: String, integer: Bool) -> FieldValue? {
        let t = text.trimmingCharacters(in: .whitespaces).replacingOccurrences(of: ",", with: ".")
        if t.isEmpty { return .empty }
        guard let n = Double(t) else { return nil }
        return .number(value: integer ? n.rounded() : n)
    }

    public static func numberText(_ v: FieldValue, integer: Bool) -> String {
        guard case let .number(n) = v else { return "" }
        return integer ? String(Int64(n.rounded())) : String(n)
    }

    public static func text(_ v: FieldValue) -> String {
        switch v {
        case let .text(t): return t
        case let .number(n): return String(n)
        default: return ""
        }
    }

    public static func fromText(_ text: String) -> FieldValue { text.isEmpty ? .empty : .text(value: text) }

    public static func label(_ f: FormField) -> String {
        switch f.kind {
        case .length: return "\(f.label) (cm)"
        case .points: return "\(f.label) (pt)"
        default: return f.label
        }
    }
}
