using System.Globalization;
using AppThere.Rso.Ffi;

namespace AppThere.Rso.Shell;

/// Form values as a native form shows them: a colour as `#RRGGBB`, a choice by its index.
public static class FormValues
{
    public static string ColorText(FieldValue v) => v switch
    {
        FieldValue.Number n => $"#{(int)n.Value & 0xFFFFFF:X6}",
        FieldValue.Text t => t.Value,
        _ => "",
    };

    /// A colour typed as `#RRGGBB` or `RRGGBB`; Empty when blank, null when it isn't one.
    public static FieldValue? ParseColor(string text)
    {
        var t = text.Trim().TrimStart('#');
        if (t.Length == 0)
        {
            return new FieldValue.Empty();
        }
        return t.Length == 6 && int.TryParse(t, NumberStyles.HexNumber, CultureInfo.InvariantCulture, out var rgb)
            ? new FieldValue.Number(rgb)
            : null;
    }

    /// Which option a value picks, or -1.
    public static int ChoiceIndex(ChoiceOption[] options, FieldValue v) => v is FieldValue.Number n
        ? Array.FindIndex(options, o => o.Value == (long)Math.Round(n.Value))
        : -1;

    public static FieldValue Choice(ChoiceOption[] options, int index) =>
        index >= 0 && index < options.Length ? new FieldValue.Number(options[index].Value) : new FieldValue.Empty();

    public static double Number(FieldValue v) => v is FieldValue.Number n ? n.Value : double.NaN;

    public static FieldValue FromNumber(double value, bool integer) => double.IsNaN(value)
        ? new FieldValue.Empty()
        : new FieldValue.Number(integer ? Math.Round(value) : value);

    public static string Text(FieldValue v) => v switch
    {
        FieldValue.Text t => t.Value,
        FieldValue.Number n => n.Value.ToString(CultureInfo.CurrentCulture),
        _ => "",
    };

    public static FieldValue FromText(string text) =>
        text.Length == 0 ? new FieldValue.Empty() : new FieldValue.Text(text);

    /// The label a form shows for a field, with its unit.
    public static string Label(FormField f) => f.Kind switch
    {
        FieldKind.Length => $"{f.Label} (cm)",
        FieldKind.Points => $"{f.Label} (pt)",
        _ => f.Label,
    };
}
