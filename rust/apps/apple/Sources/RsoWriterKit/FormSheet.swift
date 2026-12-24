import RsoFfi
import RsoShell
import SwiftUI

/// A form the document asks for (Insert Table, Paragraph), built from its fields. What's typed
/// stays text until OK, which refuses what doesn't parse.
struct FormSheet: View {
    let form: FormSpec
    let onDone: ([FieldValue]?) -> Void
    @State private var texts: [String]
    @State private var problem: String?

    init(form: FormSpec, values: [FieldValue], onDone: @escaping ([FieldValue]?) -> Void) {
        self.form = form
        self.onDone = onDone
        _texts = State(initialValue: zip(form.fields, values).map { Self.initial($0, $1) })
    }

    var body: some View {
        NavigationStack {
            Form {
                ForEach(Array(form.fields.enumerated()), id: \.offset) { i, f in
                    field(f, $texts[i])
                }
                if let problem { Text(problem).foregroundStyle(.red) }
            }
            .navigationTitle(form.plainTitle)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { onDone(nil) } }
                ToolbarItem(placement: .confirmationAction) {
                    Button("OK", action: ok).accessibilityIdentifier("form-ok")
                }
            }
        }
        #if os(macOS)
        .frame(minWidth: 360, minHeight: 240)
        #endif
    }

    private func ok() {
        let parsed = zip(form.fields, texts).map { Self.parse($0, $1) }
        if let bad = parsed.firstIndex(where: { $0 == nil }) {
            problem = "“\(texts[bad])” isn't a valid \(FormValues.label(form.fields[bad]).lowercased())"
        } else {
            onDone(parsed.map { $0! })
        }
    }

    @ViewBuilder
    private func field(_ f: FormField, _ text: Binding<String>) -> some View {
        let label = FormValues.label(f)
        switch f.kind {
        case .bool:
            Toggle(label, isOn: Binding(get: { text.wrappedValue == "true" }, set: { text.wrappedValue = $0 ? "true" : "false" }))
        case let .choice(options):
            Picker(label, selection: Binding(get: { Int(text.wrappedValue) ?? -1 }, set: { text.wrappedValue = String($0) })) {
                ForEach(Array(options.enumerated()), id: \.offset) { i, o in Text(o.label).tag(i) }
            }
        default:
            TextField(label, text: text)
                .accessibilityIdentifier("field-\(f.name)")
                #if os(iOS)
                .keyboardType(Self.keyboard(f.kind))
                #endif
        }
    }

    #if os(iOS)
    private static func keyboard(_ k: FieldKind) -> UIKeyboardType {
        switch k {
        case .integer: return .numberPad
        case .length, .points: return .decimalPad
        default: return .default
        }
    }
    #endif

    static func initial(_ f: FormField, _ v: FieldValue) -> String {
        switch f.kind {
        case .bool: if case .bool(true) = v { return "true" } else { return "false" }
        case .color: return FormValues.colorText(v)
        case let .choice(options): return FormValues.choiceIndex(options, v).map(String.init) ?? "-1"
        case .integer: return FormValues.numberText(v, integer: true)
        case .length, .points: return FormValues.numberText(v, integer: false)
        case .text: return FormValues.text(v)
        }
    }

    static func parse(_ f: FormField, _ text: String) -> FieldValue? {
        switch f.kind {
        case .bool: return .bool(value: text == "true")
        case .color: return FormValues.parseColor(text)
        case let .choice(options): return FormValues.choice(options, Int(text))
        case .integer: return FormValues.parseNumber(text, integer: true)
        case .length, .points: return FormValues.parseNumber(text, integer: false)
        case .text: return FormValues.fromText(text)
        }
    }
}
