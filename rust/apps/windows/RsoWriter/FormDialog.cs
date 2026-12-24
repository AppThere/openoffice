using AppThere.Rso.Ffi;
using AppThere.Rso.Shell;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace AppThere.Rso.Writer;

/// A form from the UI model shown as a ContentDialog, each field as the native control for its
/// kind; the GTK app's `FormDialog` does the same with GTK widgets.
static class FormDialog
{
    public static async Task<FieldValue[]?> ShowAsync(FormSpec form, FieldValue[] values, XamlRoot root)
    {
        var panel = new StackPanel { Spacing = 12, MinWidth = 320 };
        var read = new List<Func<FieldValue?>>();
        foreach (var (field, value) in form.Fields.Zip(values))
        {
            var label = FormValues.Label(field);
            switch (field.Kind)
            {
                case FieldKind.Bool:
                {
                    var c = new CheckBox { Content = label, IsChecked = value is FieldValue.Bool { Value: true } };
                    panel.Children.Add(c);
                    read.Add(() => new FieldValue.Bool(c.IsChecked == true));
                    break;
                }
                case FieldKind.Choice ch:
                {
                    var c = new ComboBox
                    {
                        Header = label,
                        ItemsSource = ch.Options.Select(o => o.Label).ToList(),
                        SelectedIndex = FormValues.ChoiceIndex(ch.Options, value),
                        MinWidth = 200,
                    };
                    panel.Children.Add(c);
                    read.Add(() => FormValues.Choice(ch.Options, c.SelectedIndex));
                    break;
                }
                case FieldKind.Color:
                {
                    var t = new TextBox { Header = label, Text = FormValues.ColorText(value), PlaceholderText = "#RRGGBB" };
                    panel.Children.Add(t);
                    read.Add(() => FormValues.ParseColor(t.Text));
                    break;
                }
                case FieldKind.Integer i:
                    read.Add(AddNumber(panel, label, value, i.Min, i.Max, 1, integer: true));
                    break;
                case FieldKind.Length l:
                    read.Add(AddNumber(panel, label, value, l.MinCm, l.MaxCm, 0.1, integer: false));
                    break;
                case FieldKind.Points p:
                    read.Add(AddNumber(panel, label, value, p.Min, p.Max, 0.5, integer: false));
                    break;
                default:
                {
                    var t = new TextBox { Header = label, Text = FormValues.Text(value) };
                    panel.Children.Add(t);
                    read.Add(() => FormValues.FromText(t.Text));
                    break;
                }
            }
        }
        while (true)
        {
            var dialog = new ContentDialog
            {
                Title = form.PlainTitle,
                Content = new ScrollViewer { Content = panel },
                PrimaryButtonText = "OK",
                CloseButtonText = "Cancel",
                DefaultButton = ContentDialogButton.Primary,
                XamlRoot = root,
            };
            if (await dialog.ShowAsync() != ContentDialogResult.Primary)
            {
                return null;
            }
            var result = read.Select(r => r()).ToArray();
            if (result.All(r => r is not null))
            {
                return result!;
            }
            // A value that isn't one (a colour that isn't #RRGGBB): show the form again.
            dialog.Content = null;
        }
    }

    static Func<FieldValue?> AddNumber(
        StackPanel panel, string label, FieldValue value, double min, double max, double step, bool integer)
    {
        var n = new NumberBox
        {
            Header = label,
            Minimum = min,
            Maximum = max,
            SmallChange = step,
            Value = FormValues.Number(value),
            SpinButtonPlacementMode = NumberBoxSpinButtonPlacementMode.Compact,
            ValidationMode = NumberBoxValidationMode.InvalidInputOverwritten,
        };
        panel.Children.Add(n);
        return () => FormValues.FromNumber(n.Value, integer);
    }
}
